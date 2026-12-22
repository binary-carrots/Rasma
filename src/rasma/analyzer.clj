(ns rasma.analyzer
  "Step A of the analyzer: turns the reader's forms into a model, and checks
  every rule that needs no knowledge of GTK.

  The model is plain data. Every map in it has a :span that points back at
  the source. Its shape:

    {:usings    [{:library \"Gtk\" :version \"4.0\" :span ..}]
     :objects   [<object> ..]                     ; top-level objects
     :menus     [<menu> ..]
     :template  <template> or nil}

    <menu>     {:kind :menu :id \"primary-menu\"
                :children [<section> | <submenu> | <item> ..] :span ..}
    <section>  {:kind :section :attributes [<attribute> ..] :children [..]}
    <submenu>  {:kind :submenu :attributes [<attribute> ..] :children [..]}
    <item>     {:kind :item :attributes [<attribute> ..]}
    <attribute> {:name \"label\" :value <scalar> or <translatable> ..}

    <object>   {:kind :object :type \"Gtk.Box\" :origin :library
                :id \"x\" or nil
                :properties [{:name \"spacing\" :value <value> ..}]
                :children   [<object> ..]
                :relations  [{:name \"top\" :children [<object> ..]}]
                :signals    [{:kind :signal :name \"clicked\" :callback \"f\" ..}]
                :tags       [<tag> ..]
                :templates  [<template> ..]      ; nested, see below
                :span ..}

    <tag>      {:kind :tag :name \"setter\"
                :attributes [{:name \"object\" :value <scalar> ..}]
                :content    [<scalar> | <translatable> | <tag> ..]
                :span ..}

    <template> an <object>, but {:kind :template :name \"MyWindow\" :origin :app
               :extends {:type \"Adw.ApplicationWindow\" :origin :library}
                        or nil}

  A type name is either a library type, written Namespace.Class, or an
  application type, written app/Name. The model keeps the name without the
  app/ prefix, with :origin saying which kind it is (:library or :app).

    <value>    {:kind :string/:integer/:float/:boolean/:nil/:symbol :value ..}
               {:kind :vector :items [<value> ..]}
               {:kind :translatable :text .. :context .. :comments ..}
               {:kind :binding :source \"template\" :property \"file_path\"}
               <object>

  A template nested inside an object is a separate document (GTK embeds it
  as text, for example in a list item factory), so its ids are separate.

  The analyzer collects every error it finds instead of stopping at the
  first. Errors about the structure of the file come first. Errors about
  references (ids) are only reported once the structure is clean, so that
  one mistake does not cause a cascade of others."
  (:require [clojure.string :as string]
            [clojure.walk :as walk]
            [rasma.ast :as ast]
            [rasma.errors :as errors]
            [rasma.options :as options]
            [rasma.suggest :as suggest]
            [rasma.sugar :as sugar]))

(def ^:private special-forms
  (into #{"using" "template" "on" "tag" "_" "bind" "menu"} sugar/names))

;; --- Type names ------------------------------------------------------------
;;
;; The spelling of a type name says who owns the type. GType names cannot
;; contain a dot, so a dotted name can only come from a library.

(def ^:private library-type-pattern
  #"[A-Za-z][A-Za-z0-9_]*\.[A-Za-z_][A-Za-z0-9_]*")

(def ^:private application-type-pattern
  #"app/([A-Za-z_][A-Za-z0-9_+-]*)")

(def ^:private plain-name-pattern
  #"[A-Za-z_][A-Za-z0-9_+-]*")

(defn- type-info
  "Classifies a type name written in a type position. Returns
  {:type name :origin :library or :app}, or nil if it is not a valid name.
  The app/ prefix is not part of the type."
  [text]
  (if (re-matches library-type-pattern text)
    {:type text :origin :library}
    (when-let [[_ application-name] (re-matches application-type-pattern text)]
      {:type application-name :origin :app})))

;; --- Context -------------------------------------------------------------
;;
;; The context holds what is collected while walking the forms. It uses
;; atoms because errors are gathered from deep inside the recursion.

(defn- make-doc
  "A document has its own ids. The file is one; so is each nested template."
  [template?]
  {:ids (atom {})
   :refs (atom [])
   :template? (atom template?)})

(defn- new-doc
  [ctx template?]
  (let [doc (make-doc template?)]
    (swap! (:docs ctx) conj doc)
    (assoc ctx :doc doc)))

(defn- report!
  "Records an error and returns nil, so callers can use it as a value."
  [ctx kind span data]
  (swap! (:errors ctx) conj (errors/error-map kind span data))
  nil)

(defn- register-id!
  [ctx id span]
  (let [ids (:ids (:doc ctx))]
    (if-let [first-span (get @ids id)]
      (report! ctx :duplicate-id span {:id id :first-span first-span})
      (swap! ids assoc id span))))

(defn- add-ref!
  [ctx object-id span]
  (swap! (:refs (:doc ctx)) conj {:name object-id :span span}))

;; --- Small helpers -------------------------------------------------------

(defn- kind?
  [node kind]
  (= kind (:kind node)))

(defn- text-of
  "The name of a symbol or keyword node, as a string."
  [node]
  (if (kind? node :keyword)
    (name (:value node))
    (str (:value node))))

(defn- head-name
  "The name of the symbol a list starts with, or nil."
  [list-node]
  (let [head (first (:value list-node))]
    (when (kind? head :symbol)
      (str (:value head)))))

(defn- join-spans
  [from to]
  (ast/make-span (:start-offset from) (:end-offset to)
                 (:start-line from) (:start-column from)
                 (:end-line to) (:end-column to)))

(defn- node-text
  [ctx node]
  (subs (:source ctx)
        (:start-offset (:span node))
        (:end-offset (:span node))))

(defn- malformed!
  [ctx node form usage]
  (report! ctx :malformed-form (:span node) {:form form :usage usage}))

(defn- misplaced!
  [ctx node form]
  (report! ctx :misplaced-form (:span node) {:form form}))

(defn- invalid-list!
  [ctx node]
  (let [head (first (:value node))]
    (if (nil? head)
      (report! ctx :invalid-list (:span node) {:problem :empty})
      (report! ctx :invalid-list (:span node)
               {:problem :bad-head :found (:kind head)}))))

(declare analyze-object analyze-value analyze-template)

;; --- Options and properties ----------------------------------------------

(defn- read-symbol-value
  "Reads `:keyword symbol` from the front of `items`. Returns
  [remaining-items symbol-node-or-nil]."
  [ctx items]
  (let [key-node (first items)
        value-node (second items)
        what (str ":" (text-of key-node))]
    (cond
      (or (nil? value-node) (kind? value-node :keyword))
      (do (report! ctx :missing-value (:span key-node)
                   {:keyword (text-of key-node)})
          [(rest items) nil])

      (not (kind? value-node :symbol))
      (do (report! ctx :wrong-value-type (:span value-node)
                   {:what what :expected :symbol :found (:kind value-node)})
          [(nnext items) nil])

      :else
      [(nnext items) value-node])))

(defn- parse-options
  "Reads keyword/value pairs (see rasma.options/parse)."
  [ctx form-name items spec]
  (options/parse (fn [kind span data] (report! ctx kind span data))
                 form-name items spec))

(defn- read-property
  "Reads `:keyword value` from the front of `items`. Returns
  [remaining-items property-or-nil]."
  [ctx items]
  (let [key-node (first items)
        value-node (second items)]
    (if (or (nil? value-node) (kind? value-node :keyword))
      (do (report! ctx :missing-value (:span key-node)
                   {:keyword (text-of key-node)})
          [(rest items) nil])
      [(nnext items)
       (when-let [value (analyze-value ctx value-node)]
         (cond-> {:name (text-of key-node)
                  :value value
                  :name-span (:span key-node)
                  :span (join-spans (:span key-node) (:span value-node))}
           (:from key-node) (assoc :from (:from key-node))))])))

;; --- Values ----------------------------------------------------------------

(defn- analyze-translatable
  [ctx node]
  (let [[_ text & options] (:value node)]
    (if-not (and text (kind? text :string))
      (malformed! ctx node "_" "(_ \"Hello\" :context \"menu\")")
      (when-let [parsed (parse-options ctx "_" options
                                       {:context :string :comments :string})]
        {:kind :translatable
         :text (:value text)
         :context (some-> (:context parsed) :value)
         :comments (some-> (:comments parsed) :value)
         :span (:span node)}))))

(defn- analyze-binding
  [ctx node]
  (let [args (rest (:value node))
        source-node (first args)]
    (if (and (= 1 (count args))
             (kind? source-node :symbol)
             (re-matches #"[^.]+\..+" (text-of source-node)))
      (let [[object property] (string/split (text-of source-node) #"\." 2)]
        (add-ref! ctx object (:span source-node))
        {:kind :binding
         :source object
         :property property
         :span (:span node)})
      (malformed! ctx node "bind" "(bind template.property)"))))

(defn- analyze-list-value
  [ctx node]
  (let [head (first (:value node))
        form-name (head-name node)]
    (cond
      (nil? head)
      (invalid-list! ctx node)

      (kind? head :keyword)
      (report! ctx :unexpected-form (:span node)
               {:found :relation :where :value})

      (nil? form-name)
      (invalid-list! ctx node)

      (= form-name "_")
      (analyze-translatable ctx node)

      (= form-name "bind")
      (analyze-binding ctx node)

      (contains? special-forms form-name)
      (misplaced! ctx node form-name)

      :else
      (analyze-object ctx node))))

(defn- analyze-value
  [ctx node]
  (case (:kind node)
    (:string :integer :float :boolean :nil :symbol)
    {:kind (:kind node) :value (:value node) :span (:span node)}

    :vector
    {:kind :vector
     :items (filterv some? (mapv #(analyze-value ctx %) (:value node)))
     :span (:span node)}

    :map
    (report! ctx :map-not-supported (:span node) {})

    :keyword
    (report! ctx :unexpected-form (:span node)
             {:found :keyword :where :value})

    :list
    (analyze-list-value ctx node)))

;; --- Forms inside objects ---------------------------------------------------

(defn- analyze-signal
  [ctx node]
  (let [[_ signal-node callback-node & options] (:value node)]
    (if-not (and signal-node callback-node
                 (kind? signal-node :symbol)
                 (kind? callback-node :symbol))
      (malformed! ctx node "on" "(on clicked save_file)")
      (when-let [parsed (parse-options ctx "on" options
                                       {:after :boolean
                                        :swapped :boolean
                                        :object :symbol})]
        (when-let [object (:object parsed)]
          (add-ref! ctx (text-of object) (:span object)))
        {:kind :signal
         :name (text-of signal-node)
         :callback (text-of callback-node)
         :options (cond-> {}
                    (:after parsed) (assoc :after (:value (:after parsed)))
                    (:swapped parsed) (assoc :swapped (:value (:swapped parsed)))
                    (:object parsed) (assoc :object (text-of (:object parsed))))
         :span (:span node)}))))

(def ^:private tag-name-pattern
  #"[A-Za-z_][A-Za-z0-9_-]*")

(def ^:private scalar-kinds
  #{:string :integer :float :boolean :symbol})

(declare analyze-tag)

(defn- analyze-tag-content
  "Analyzes one content form of a tag. Returns the content, or nil."
  [ctx node]
  (cond
    (contains? scalar-kinds (:kind node))
    {:kind (:kind node) :value (:value node) :span (:span node)}

    (kind? node :map)
    (report! ctx :map-not-supported (:span node) {})

    (and (kind? node :list) (= "_" (head-name node)))
    (analyze-translatable ctx node)

    (and (kind? node :list) (= "tag" (head-name node)))
    (analyze-tag ctx node)

    (and (kind? node :list) (contains? special-forms (head-name node)))
    (misplaced! ctx node (head-name node))

    :else
    (report! ctx :unexpected-form (:span node)
             {:found (:kind node) :where :tag})))

(defn- read-attribute
  "Reads `:name value` from the front of `items`. Returns
  [remaining-items attribute-or-nil]."
  [ctx items]
  (let [key-node (first items)
        value-node (second items)]
    (cond
      (or (nil? value-node) (kind? value-node :keyword))
      (do (report! ctx :missing-value (:span key-node)
                   {:keyword (text-of key-node)})
          [(rest items) nil])

      (not (contains? scalar-kinds (:kind value-node)))
      (do (report! ctx :wrong-value-type (:span value-node)
                   {:what (str ":" (text-of key-node))
                    :expected :scalar
                    :found (:kind value-node)})
          [(nnext items) nil])

      :else
      [(nnext items)
       {:name (text-of key-node)
        :value {:kind (:kind value-node)
                :value (:value value-node)
                :span (:span value-node)}
        :name-span (:span key-node)
        :span (join-spans (:span key-node) (:span value-node))}])))

(defn- analyze-tag
  "Analyzes `(tag name :attribute value content ...)`, which stands for one
  custom XML element of a GtkBuilder definition. Keyword/value pairs are
  attributes. Every other form is content."
  [ctx node]
  (let [[_ name-node & items] (:value node)]
    (cond
      (not (and name-node (kind? name-node :symbol)))
      (malformed! ctx node "tag" "(tag name :attribute value content)")

      (not (re-matches tag-name-pattern (text-of name-node)))
      (report! ctx :invalid-tag-name (:span name-node)
               {:name (text-of name-node)})

      :else
      (loop [items items
             attributes []
             content []]
        (cond
          (empty? items)
          {:kind :tag
           :name (text-of name-node)
           :attributes attributes
           :content content
           :span (:span node)}

          (kind? (first items) :keyword)
          (let [[remaining attribute] (read-attribute ctx items)
                existing (when attribute
                           (first (filter #(= (:name %) (:name attribute))
                                          attributes)))]
            (when existing
              (report! ctx :duplicate-attribute (:name-span attribute)
                       {:name (:name attribute)
                        :first-span (:name-span existing)
                        :in "tag"}))
            (recur remaining
                   (if (and attribute (not existing))
                     (conj attributes attribute)
                     attributes)
                   content))

          :else
          (let [part (analyze-tag-content ctx (first items))]
            (recur (rest items)
                   attributes
                   (cond-> content part (conj part)))))))))

(defn- object-form?
  [node]
  (and (kind? node :list)
       (let [form-name (head-name node)]
         (and form-name (not (contains? special-forms form-name))))))

(defn- analyze-relation
  [ctx node]
  (let [[head & items] (:value node)]
    {:name (text-of head)
     :children (vec
                (keep (fn [child]
                        (cond
                          (object-form? child)
                          (analyze-object ctx child)

                          (and (kind? child :list) (head-name child)
                               (contains? special-forms (head-name child)))
                          (misplaced! ctx child (head-name child))

                          :else
                          (report! ctx :unexpected-form (:span child)
                                   {:found (:kind child) :where :relation})))
                      items))
     :span (:span node)}))

(defn- analyze-list-item
  "Analyzes a list inside an object and adds the result to `model`."
  [ctx item model]
  (let [head (first (:value item))
        form-name (head-name item)]
    (cond
      (nil? head)
      (do (invalid-list! ctx item) model)

      (kind? head :keyword)
      (update model :relations conj (analyze-relation ctx item))

      (nil? form-name)
      (do (invalid-list! ctx item) model)

      (= form-name "on")
      (if-let [signal (analyze-signal ctx item)]
        (update model :signals conj signal)
        model)

      (= form-name "tag")
      (if-let [tag (analyze-tag ctx item)]
        (update model :tags conj tag)
        model)

      (= form-name "template")
      (if-let [template (analyze-template (new-doc ctx true) item)]
        (update model :templates conj template)
        model)

      (contains? special-forms form-name)
      (do (misplaced! ctx item form-name) model)

      :else
      (if-let [object (analyze-object ctx item)]
        (update model :children conj object)
        model))))

(defn- add-id
  [ctx model id-node key-node]
  (cond
    (nil? id-node)
    model

    (:id model)
    (do (report! ctx :duplicate-property (:span key-node)
                 {:name "id" :first-span (:id-span model)})
        model)

    ;; `template` is how a binding refers to the template being defined
    (= "template" (text-of id-node))
    (do (report! ctx :reserved-id (:span id-node) {:id "template"})
        model)

    :else
    (do (register-id! ctx (text-of id-node) (:span id-node))
        (assoc model :id (text-of id-node) :id-span (:span id-node)))))

(defn- add-property
  [ctx model property]
  (if-not property
    model
    (if-let [existing (first (filter #(= (:name %) (:name property))
                                     (:properties model)))]
      (do (report! ctx :duplicate-property (:name-span property)
                   (cond-> {:name (:name property)
                            :first-span (:name-span existing)}
                     (:from property) (assoc :from (:from property))
                     (:from existing) (assoc :first-from (:from existing))))
          model)
      (update model :properties conj property))))

(def ^:private empty-body
  {:id nil
   :properties []
   :children []
   :relations []
   :signals []
   :tags []
   :templates []})

(defn- analyze-body
  "Analyzes what is inside an object or a template: properties, children,
  relations, signals, tags and nested templates."
  [ctx items template?]
  (loop [items items
         model empty-body]
    (if (empty? items)
      model
      (let [item (first items)]
        (cond
          (kind? item :keyword)
          (let [option (:value item)]
            (cond
              (= option :id)
              (let [[remaining id-node] (read-symbol-value ctx items)]
                (recur remaining (add-id ctx model id-node item)))

              (and template? (= option :extends))
              (let [[remaining parent-node] (read-symbol-value ctx items)
                    info (when parent-node (type-info (text-of parent-node)))]
                (when (and parent-node (not info))
                  (report! ctx :invalid-type-name (:span parent-node)
                           {:name (text-of parent-node) :where :extends}))
                (recur remaining
                       (if info
                         (assoc model :extends info :extends-span (:span parent-node))
                         model)))

              :else
              (let [[remaining property] (read-property ctx items)]
                (recur remaining (add-property ctx model property)))))

          (and (kind? item :list) (sugar/sugar-form? (head-name item)))
          (let [result (sugar/expand (head-name item) item
                                     (fn [kind span data]
                                       (report! ctx kind span data)))]
            (doseq [{:keys [name span]} (:refs result)]
              (add-ref! ctx name span))
            ;; the expansion is analyzed in place of the form
            (recur (concat (:items result) (rest items)) model))

          (kind? item :list)
          (recur (rest items) (analyze-list-item ctx item model))

          (kind? item :map)
          (do (report! ctx :map-not-supported (:span item) {})
              (recur (rest items) model))

          :else
          (do (report! ctx :unexpected-form (:span item)
                       {:found (:kind item) :where :object})
              (recur (rest items) model)))))))

(defn- analyze-object
  [ctx node]
  (let [[head & items] (:value node)
        info (type-info (text-of head))]
    (when-not info
      (report! ctx :invalid-type-name (:span head)
               {:name (text-of head) :where :object}))
    ;; Keep going, so that the problems inside are reported in the same run.
    (merge {:kind :object
            :type (or (:type info) (text-of head))
            :origin (:origin info)
            :span (:span node)}
           (analyze-body ctx items false))))

(defn- template-name-origin
  "A plain name defines an application type. A dotted name, like
  Gtk.ListItem, is an existing library type."
  [text]
  (cond
    (re-matches library-type-pattern text) :library
    (re-matches plain-name-pattern text) :app))

(defn- analyze-template
  [ctx node]
  (let [[_ name-node & items] (:value node)]
    (if-not (and name-node (kind? name-node :symbol))
      (malformed! ctx node "template"
                  "(template MyWindow :extends Adw.ApplicationWindow ...)")
      (let [origin (template-name-origin (text-of name-node))]
        (when-not origin
          (report! ctx :invalid-type-name (:span name-node)
                   {:name (text-of name-node) :where :template-name}))
        (let [body (analyze-body ctx items true)]
          (merge {:kind :template
                  :name (text-of name-node)
                  :origin origin
                  :span (:span node)}
                 body
                 {:extends (:extends body)}))))))

;; --- Menus -----------------------------------------------------------------------
;;
;;   (menu primary-menu
;;     (section
;;       {:label (_ "Preferences") :action "app.preferences"}))
;;
;; An item is a map of attributes. A section or a submenu has its own
;; attributes as keyword pairs, followed by what it contains.

(def ^:private menu-usage
  "(menu primary-menu (section {:label \"Open\" :action \"app.open\"}))")

(def ^:private item-usage
  "{:label \"Open\" :action \"app.open\"}")

(declare analyze-menu-child)

(defn- analyze-menu-value
  "Analyzes the value of a menu attribute: a simple value or a translatable
  string. Returns the value, or nil."
  [ctx key-node value-node]
  (cond
    (contains? scalar-kinds (:kind value-node))
    {:kind (:kind value-node) :value (:value value-node) :span (:span value-node)}

    (and (kind? value-node :list) (= "_" (head-name value-node)))
    (analyze-translatable ctx value-node)

    :else
    (report! ctx :wrong-value-type (:span value-node)
             {:what (str ":" (text-of key-node))
              :expected :menu-value
              :found (:kind value-node)})))

(defn- menu-attribute
  [ctx key-node value-node]
  (when-let [value (analyze-menu-value ctx key-node value-node)]
    {:name (text-of key-node)
     :value value
     :name-span (:span key-node)
     :span (join-spans (:span key-node) (:span value-node))}))

(defn- add-menu-attribute
  "Adds `attribute` (or nothing, if it is nil) to `attributes`, reporting an
  attribute that is already there. `in` says what the attributes belong to."
  [ctx attributes attribute in]
  (cond
    (nil? attribute)
    attributes

    (some #(= (:name %) (:name attribute)) attributes)
    (do (report! ctx :duplicate-attribute (:name-span attribute)
                 {:name (:name attribute)
                  :first-span (:name-span (first (filter #(= (:name %) (:name attribute))
                                                         attributes)))
                  :in in})
        attributes)

    :else
    (conj attributes attribute)))

(defn- analyze-menu-item
  "Analyzes an item, which is written as a map of attributes."
  [ctx node]
  (let [pairs (partition 2 (:value node))]
    (if (empty? pairs)
      (malformed! ctx node "menu item" item-usage)
      {:kind :item
       :attributes (reduce
                    (fn [attributes [key-node value-node]]
                      (if (kind? key-node :keyword)
                        (add-menu-attribute ctx attributes
                                            (menu-attribute ctx key-node value-node)
                                            "menu item")
                        (do (report! ctx :unexpected-form (:span key-node)
                                     {:found (:kind key-node) :where :menu-item})
                            attributes)))
                    []
                    pairs)
       :span (:span node)})))

(defn- analyze-menu-group
  "Analyzes a section or a submenu. `group-kind` is :section or :submenu."
  [ctx node group-kind]
  (let [[_ & items] (:value node)]
    (loop [items items
           attributes []
           children []]
      (cond
        (empty? items)
        {:kind group-kind
         :attributes attributes
         :children children
         :span (:span node)}

        (kind? (first items) :keyword)
        (let [key-node (first items)
              value-node (second items)]
          (if (or (nil? value-node) (kind? value-node :keyword))
            (do (report! ctx :missing-value (:span key-node)
                         {:keyword (text-of key-node)})
                (recur (rest items) attributes children))
            (recur (nnext items)
                   (add-menu-attribute ctx attributes
                                       (menu-attribute ctx key-node value-node)
                                       (name group-kind))
                   children)))

        :else
        (let [child (analyze-menu-child ctx (first items))]
          (recur (rest items) attributes (cond-> children child (conj child))))))))

(defn- analyze-menu-child
  [ctx node]
  (cond
    (kind? node :map)
    (analyze-menu-item ctx node)

    (and (kind? node :list) (= "section" (head-name node)))
    (analyze-menu-group ctx node :section)

    (and (kind? node :list) (= "submenu" (head-name node)))
    (analyze-menu-group ctx node :submenu)

    :else
    (report! ctx :unexpected-form (:span node)
             {:found (:kind node) :where :menu})))

(defn- analyze-menu-children
  "The top of a menu has no attributes of its own, only contents."
  [ctx items]
  (loop [items items
         children []]
    (cond
      (empty? items)
      children

      (kind? (first items) :keyword)
      (do (report! ctx :unexpected-form (:span (first items))
                   {:found :keyword :where :menu})
          ;; skip the value too, so that one mistake is reported once
          (recur (if (and (second items) (not (kind? (second items) :keyword)))
                   (nnext items)
                   (rest items))
                 children))

      :else
      (let [child (analyze-menu-child ctx (first items))]
        (recur (rest items) (cond-> children child (conj child)))))))

(defn- analyze-menu
  [ctx node]
  (let [[_ id-node & items] (:value node)]
    (if-not (and id-node (kind? id-node :symbol))
      (malformed! ctx node "menu" menu-usage)
      (do
        (if (= "template" (text-of id-node))
          (report! ctx :reserved-id (:span id-node) {:id "template"})
          (register-id! ctx (text-of id-node) (:span id-node)))
        {:kind :menu
         :id (text-of id-node)
         :children (analyze-menu-children ctx items)
         :span (:span node)}))))

;; --- The top level of a file --------------------------------------------------

(defn- analyze-using
  [ctx node]
  (let [args (rest (:value node))]
    (if (and (= 2 (count args))
             (kind? (first args) :symbol)
             (contains? #{:integer :float} (:kind (second args))))
      {:library (text-of (first args))
       :version (node-text ctx (second args))
       :span (:span node)}
      (malformed! ctx node "using" "(using Gtk 4.0)"))))

(defn- add-template
  [ctx model node]
  (if (:template model)
    (do (report! ctx :multiple-templates (:span node)
                 {:first-span (:span (:template model))})
        model)
    (let [doc-template? (:template? (:doc ctx))]
      (reset! doc-template? true)
      (if-let [template (analyze-template ctx node)]
        (assoc model :template template)
        model))))

(defn- note-content!
  "Remembers the first form that needs GTK, to point at it if GTK was not
  declared."
  [ctx node]
  (swap! (:first-content ctx) #(or % (:span node))))

(defn- check-gtk-declared!
  "A file that has objects must say which GTK it is for. Nothing is reported
  if a `using` form was broken, because the broken form is the real problem."
  [ctx model]
  (when (and @(:first-content ctx)
             (not @(:using-failed ctx))
             (not-any? #(= "Gtk" (:library %)) (:usings model)))
    (report! ctx :missing-using @(:first-content ctx)
             {:library "Gtk" :usage "(using Gtk 4.0)"})))

(defn- analyze-top-level-list
  [ctx model node]
  (let [head (first (:value node))
        form-name (head-name node)]
    (cond
      (nil? head)
      (do (invalid-list! ctx node) model)

      (kind? head :keyword)
      (do (report! ctx :unexpected-form (:span node)
                   {:found :relation :where :top-level})
          model)

      (nil? form-name)
      (do (invalid-list! ctx node) model)

      (= form-name "using")
      (if-let [using (analyze-using ctx node)]
        (update model :usings conj using)
        (do (reset! (:using-failed ctx) true) model))

      (= form-name "template")
      (do (note-content! ctx node)
          (add-template ctx model node))

      (= form-name "menu")
      (do (note-content! ctx node)
          (if-let [menu (analyze-menu ctx node)]
            (update model :menus conj menu)
            model))

      (contains? special-forms form-name)
      (do (misplaced! ctx node form-name) model)

      :else
      (do (note-content! ctx node)
          (if-let [object (analyze-object ctx node)]
            (update model :objects conj object)
            model)))))

(defn- analyze-top-level
  [ctx forms]
  (reduce (fn [model node]
            (if (kind? node :list)
              (analyze-top-level-list ctx model node)
              (do (report! ctx :unexpected-form (:span node)
                           {:found (:kind node) :where :top-level})
                  model)))
          {:usings [] :objects [] :menus [] :template nil}
          forms))

;; --- References -----------------------------------------------------------------

(defn- reference-errors
  "Checks that the ids that are used have been defined."
  [ctx]
  (for [doc @(:docs ctx)
        {:keys [name span]} @(:refs doc)
        :let [ids (set (keys @(:ids doc)))
              template? @(:template? doc)]
        :when (not (or (contains? ids name)
                       (and template? (= name "template"))))]
    (errors/error-map :unknown-id span
                      {:name name
                       :suggestion (suggest/closest
                                    name
                                    (cond-> ids template? (conj "template")))})))

(defn- in-source-order
  [error-maps]
  (vec (sort-by (comp :start-offset :span) error-maps)))

(defn analyze
  "Analyzes the forms the reader produced. `source` is the text they came
  from. Returns {:model model} or {:errors [error-data ...]}."
  [forms source]
  (let [file-doc (make-doc false)
        ctx {:source source
             :errors (atom [])
             :first-content (atom nil)
             :using-failed (atom false)
             :docs (atom [file-doc])
             :doc file-doc}
        model (analyze-top-level ctx forms)
        _ (check-gtk-declared! ctx model)]
    (if (seq @(:errors ctx))
      {:errors (in-source-order @(:errors ctx))}
      (let [problems (reference-errors ctx)]
        (if (seq problems)
          {:errors (in-source-order problems)}
          {:model model})))))

(defn strip-spans
  "Returns `model` without the :span entries, to make it easy to read."
  [model]
  (walk/postwalk
   (fn [x]
     (if (and (map? x) (not (record? x)))
       (into {} (remove (fn [[k v]]
                          (or (instance? rasma.ast.Span v)
                              (contains? #{:id-span :name-span :extends-span} k)))
                        x))
       x))
   model))
