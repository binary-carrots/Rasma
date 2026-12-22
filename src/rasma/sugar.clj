(ns rasma.sugar
  "Shorthand forms. Each one expands into core Rasma, the properties and
  tags that the analyzer already understands, so nothing after this point
  knows that shorthand exists.

  A shorthand form is only valid directly inside an object or a template.
  The analyzer calls `expand` for each one it meets and analyzes what comes
  back in place of the form.

  The generated nodes point at the source of the shorthand, so errors show
  the code the user wrote. Generated keywords also carry :from, the name of
  the shorthand, so that a message can say where a property came from."
  (:require [clojure.string :as string]
            [rasma.ast :as ast]
            [rasma.options :as options]))

(def names
  #{"margins" "setters" "styles"})

(defn sugar-form?
  [form-name]
  (contains? names form-name))

;; --- Building nodes ----------------------------------------------------------

(defn- symbol-node [text span] (ast/make-node :symbol (symbol text) span))
(defn- keyword-node [text span] (ast/make-node :keyword (keyword text) span))
(defn- list-node [nodes span] (ast/make-node :list (vec nodes) span))

(defn- kind?
  [node kind]
  (= kind (:kind node)))

(defn- malformed
  [report node form-name usage]
  (report :malformed-form (:span node) {:form form-name :usage usage})
  nil)

;; --- (margins ...) -----------------------------------------------------------
;;
;; (margins :all 12)                 every side
;; (margins :inline 8 :block 4)      start and end, top and bottom
;; (margins :top 1 :bottom 2 :start 3 :end 4)
;;
;; Inside one form the more specific option wins: a side option beats
;; :inline or :block, which beat :all.

(def ^:private margin-spec
  {:all :integer :inline :integer :block :integer
   :top :integer :bottom :integer :start :integer :end :integer})

(def ^:private margin-sides
  "Each side, with the options that set it from the most general to the most
  specific."
  [[:top [:all :block :top]]
   [:bottom [:all :block :bottom]]
   [:start [:all :inline :start]]
   [:end [:all :inline :end]]])

(defn- expand-margins
  [node report]
  (let [parsed (options/parse report "margins" (rest (:value node)) margin-spec)]
    (cond
      (nil? parsed)
      nil

      (empty? parsed)
      (malformed report node "margins" "(margins :all 12)")

      :else
      {:items (vec
               (mapcat
                (fn [[side deciding]]
                  (when-let [value-node (some parsed (reverse deciding))]
                    [(assoc (keyword-node (str "margin-" (name side))
                                          (:span (:option-key value-node)))
                            :from "margins")
                     (dissoc value-node :option-key)]))
                margin-sides))
       :refs []})))

;; --- (styles [...]) -----------------------------------------------------------
;;
;; (styles ["suggested-action" "pill"]) adds the classes to the widget. It
;; becomes the <style> element, which, unlike the :css-classes property,
;; keeps the classes the widget adds itself.

(def ^:private styles-usage "(styles [\"suggested-action\" \"pill\"])")

(defn- expand-styles
  [node report]
  (let [args (rest (:value node))
        classes (when (and (= 1 (count args)) (kind? (first args) :vector))
                  (:value (first args)))
        span (:span node)]
    (cond
      (empty? classes)
      (malformed report node "styles" styles-usage)

      (not-every? #(kind? % :string) classes)
      (do (doseq [class (remove #(kind? % :string) classes)]
            (report :unexpected-form (:span class)
                    {:found (:kind class) :where :styles}))
          nil)

      :else
      {:items [(list-node
                (concat [(symbol-node "tag" span) (symbol-node "style" span)]
                        (map (fn [class]
                               (list-node [(symbol-node "tag" span)
                                           (symbol-node "class" span)
                                           (keyword-node "name" span)
                                           class]
                                          span))
                             classes))
                span)]
       :refs []})))

;; --- (setters {...}) ------------------------------------------------------------
;;
;; (setters {box.orientation vertical
;;           image.icon-size normal})
;;
;; Each entry becomes a <setter> element: the key is object.property, and the
;; value is what the property is set to. Knowing that the first part of the
;; key is an object id lets the analyzer check it.

(def ^:private setters-usage "(setters {box.orientation vertical})")

(defn- setter-value?
  [node]
  (or (contains? #{:string :integer :float :boolean :symbol} (:kind node))
      (and (kind? node :list)
           (let [head (first (:value node))]
             (and (kind? head :symbol) (= "_" (str (:value head))))))))

(defn- expand-setters
  [node report]
  (let [args (rest (:value node))
        entries (when (and (= 1 (count args)) (kind? (first args) :map))
                  (partition 2 (:value (first args))))]
    (if (empty? entries)
      (malformed report node "setters" setters-usage)
      (loop [entries entries
             seen {}
             items []
             refs []
             ok? true]
        (if (empty? entries)
          (when ok? {:items items :refs refs})
          (let [[key-node value-node] (first entries)
                target (when (kind? key-node :symbol)
                         (re-matches #"([^.]+)\.([^.]+)" (str (:value key-node))))
                span (:span key-node)]
            (cond
              (nil? target)
              (do (report :malformed-form span
                          {:form "setters" :usage setters-usage})
                  (recur (rest entries) seen items refs false))

              (not (setter-value? value-node))
              (do (report :unexpected-form (:span value-node)
                          {:found (:kind value-node) :where :setters})
                  (recur (rest entries) seen items refs false))

              (contains? seen (first target))
              (do (report :duplicate-option span
                          {:form "setters"
                           :name (first target)
                           :first-span (get seen (first target))})
                  (recur (rest entries) seen items refs false))

              :else
              (let [[_ object property] target]
                (recur (rest entries)
                       (assoc seen (first target) span)
                       (conj items
                             (list-node [(symbol-node "tag" span)
                                         (symbol-node "setter" span)
                                         (keyword-node "object" span)
                                         (symbol-node object span)
                                         (keyword-node "property" span)
                                         (symbol-node property span)
                                         value-node]
                                        span))
                       (conj refs {:name object :span span})
                       ok?)))))))))

;; --- Expanding -------------------------------------------------------------------

(defn expand
  "Expands the shorthand form `node`, called `form-name`. `report` is called
  as (report kind span data) for each problem.

  Returns {:items [node ...] :refs [{:name id :span span} ...]}, where :items
  replace the form and :refs are object ids that the form refers to, or nil
  if the form was wrong (the problems are already reported)."
  [form-name node report]
  (case form-name
    "margins" (expand-margins node report)
    "setters" (expand-setters node report)
    "styles" (expand-styles node report)))
