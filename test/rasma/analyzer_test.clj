(ns rasma.analyzer-test
  (:require [clojure.string :as string]
            [clojure.test :refer [deftest is]]
            [rasma.analyzer :as analyzer]
            [rasma.reader :as reader]))

(defn- analyze-raw
  "Analyzes `source` exactly as written."
  [source]
  (analyzer/analyze (reader/read-all source) source))

(defn- analyze-source
  "Analyzes `source`, adding the `(using Gtk 4.0)` that every file needs
  after it, so that it does not change any line or column."
  [source]
  (analyze-raw (if (string/includes? source "(using Gtk")
                 source
                 (str source "\n(using Gtk 4.0)"))))

(defn- model-of
  "The model without spans, to make it easy to compare."
  [source]
  (let [result (analyze-source source)]
    (assert (:model result) (pr-str (:errors result)))
    (analyzer/strip-spans (:model result))))

(defn- errors-of
  [source]
  (:errors (analyze-source source)))

(defn- kinds-of
  [source]
  (mapv :kind (errors-of source)))

(defn- first-error
  [source]
  (first (errors-of source)))

(defn- location
  [span]
  ((juxt :start-line :start-column :end-line :end-column) span))

;; --- Declarations ----------------------------------------------------------

(deftest using-declarations
  (is (= [{:library "Gtk" :version "4.0"} {:library "Adw" :version "1"}]
         (:usings (model-of "(using Gtk 4.0)\n(using Adw 1)")))))

(deftest a-version-keeps-the-text-that-was-written
  (is (= [{:library "Gtk" :version "4.10"}]
         (:usings (model-of "(using Gtk 4.10)")))))

(deftest malformed-using
  (doseq [source ["(using Gtk)" "(using \"Gtk\" 4.0)" "(using Gtk four)"
                  "(using Gtk 4.0 5)" "(using)"]]
    (let [error (first-error source)]
      (is (= :malformed-form (:kind error)) source)
      (is (= "using" (:form error)) source)
      (is (= "(using Gtk 4.0)" (:usage error)) source))))

;; --- Objects ---------------------------------------------------------------

(deftest an-object-with-properties-children-and-relations
  (let [model (model-of "(Gtk.Box
                           :orientation vertical
                           :spacing 12
                           (Gtk.Label :label \"Hi\")
                           (:end (Gtk.Button :label \"Go\")))")
        box (first (:objects model))]
    (is (= "Gtk.Box" (:type box)))
    (is (= [{:name "orientation" :value {:kind :symbol :value 'vertical}}
            {:name "spacing" :value {:kind :integer :value 12}}]
           (:properties box)))
    (is (= ["Gtk.Label"] (map :type (:children box))))
    (is (= [{:name "end"}] (map #(select-keys % [:name]) (:relations box))))
    (is (= ["Gtk.Button"] (map :type (:children (first (:relations box))))))))

(deftest every-kind-of-property-value
  (let [properties (:properties
                    (first (:objects
                            (model-of "(Gtk.Thing :a \"s\" :b 1 :c 1.5 :d true
                                                  :e nil :f sym :g [x y 2])"))))
        by-name (into {} (map (juxt :name :value)) properties)]
    (is (= {:kind :string :value "s"} (by-name "a")))
    (is (= {:kind :integer :value 1} (by-name "b")))
    (is (= {:kind :float :value 1.5} (by-name "c")))
    (is (= {:kind :boolean :value true} (by-name "d")))
    (is (= {:kind :nil :value nil} (by-name "e")))
    (is (= {:kind :symbol :value 'sym} (by-name "f")))
    (is (= {:kind :vector
            :items [{:kind :symbol :value 'x}
                    {:kind :symbol :value 'y}
                    {:kind :integer :value 2}]}
           (by-name "g")))))

(deftest translatable-strings
  (let [value (fn [source]
                (:value (first (:properties (first (:objects (model-of source)))))))]
    (is (= {:kind :translatable :text "Hi" :context nil :comments nil}
           (value "(Gtk.Label :label (_ \"Hi\"))")))
    (is (= {:kind :translatable :text "Open" :context "menu" :comments "A verb"}
           (value "(Gtk.Label :label (_ \"Open\" :context \"menu\" :comments \"A verb\"))")))))

(deftest bindings
  (is (= {:kind :binding :source "template" :property "file_path"}
         (:value (first (:properties
                         (first (:children
                                 (:template
                                  (model-of "(template T :extends Gtk.Box
                                               (Gtk.Label :label (bind template.file_path)))")))))))))
  (is (some? (:model (analyze-source
                      "(Gtk.Box (Gtk.Entry :id e) (Gtk.Label :label (bind e.text)))")))))

(deftest an-object-as-a-property-value
  (let [property (first (:properties
                         (first (:objects
                                 (model-of "(Adw.ToolbarView :content (Adw.PreferencesPage))")))))]
    (is (= "content" (:name property)))
    (is (= :object (:kind (:value property))))
    (is (= "Adw.PreferencesPage" (:type (:value property))))))

(deftest ids
  (is (= "title" (:id (first (:objects (model-of "(Gtk.Label :id title)")))))))

(deftest signals
  (let [model (model-of "(Gtk.Button :id other
                           (on clicked save_file)
                           (on notify::label save_file :after true :swapped false :object other))")
        signals (:signals (first (:objects model)))]
    (is (= [{:kind :signal :name "clicked" :callback "save_file" :options {}}
            {:kind :signal :name "notify::label" :callback "save_file"
             :options {:after true :swapped false :object "other"}}]
           signals))))

(deftest a-tag-mirrors-an-xml-element
  (let [model (model-of "(Adw.Breakpoint
                           :id breakpoint
                           (tag condition \"max-width: 500sp\")
                           (tag setter :object breakpoint_bin :property child label_narrow)
                           (tag setter :object image :property icon-size normal))")
        tags (:tags (first (:objects model)))]
    (is (= ["condition" "setter" "setter"] (map :name tags)))
    (is (= [] (:attributes (first tags))))
    (is (= [{:kind :string :value "max-width: 500sp"}] (:content (first tags))))
    (is (= [{:name "object" :value {:kind :symbol :value 'breakpoint_bin}}
            {:name "property" :value {:kind :symbol :value 'child}}]
           (:attributes (second tags))))
    (is (= [{:kind :symbol :value 'label_narrow}] (:content (second tags))))))

(deftest attributes-and-content-may-come-in-any-order
  (let [tag-of (fn [source]
                 (select-keys (first (:tags (first (:objects (model-of source)))))
                              [:name :attributes :content]))]
    (is (= (tag-of "(Gtk.Box (tag setter :object a :property p value))")
           (tag-of "(Gtk.Box (tag setter value :object a :property p))")
           (tag-of "(Gtk.Box (tag setter :object a value :property p))")))))

(deftest every-kind-of-tag-content
  (let [tag (first (:tags (first (:objects
                                  (model-of "(Gtk.Box (tag x \"s\" 1 1.5 true sym
                                                         (_ \"Hi\" :context \"c\")
                                                         (tag inner \"deep\" :name n)))")))))
        content (:content tag)]
    (is (= [:string :integer :float :boolean :symbol :translatable :tag]
           (map :kind content)))
    (is (= {:kind :translatable :text "Hi" :context "c" :comments nil}
           (select-keys (nth content 5) [:kind :text :context :comments])))
    (is (= "inner" (:name (nth content 6))))
    (is (= [{:name "name" :value {:kind :symbol :value 'n}}]
           (:attributes (nth content 6))))))

(deftest a-tag-needs-no-content-or-attributes
  (is (= [{:name "marks" :attributes [] :content []}]
         (map #(select-keys % [:name :attributes :content])
              (:tags (first (:objects (model-of "(Gtk.Scale (tag marks))"))))))))

(deftest tags-in-templates
  (let [model (model-of "(template T :extends Adw.Breakpoint (tag condition \"x\"))")]
    (is (= ["condition"] (map :name (:tags (:template model)))))))

(deftest tags-are-not-checked-against-anything
  ;; a generic tag cannot know that :object holds an id, so a made-up one
  ;; is not reported
  (is (some? (:model (analyze-source
                      "(Gtk.Box (tag setter :object nobody :property p v))")))))

(deftest set-is-an-ordinary-name-now
  (is (= [:invalid-type-name :unexpected-form]
         (kinds-of "(Gtk.Box (set layout :orientation vertical))"))))

(deftest a-template
  (let [model (model-of "(template MainWindow
                           :extends Adw.ApplicationWindow
                           :title \"Hi\"
                           :id window
                           (Gtk.Label))")
        template (:template model)]
    (is (= :template (:kind template)))
    (is (= "MainWindow" (:name template)))
    (is (= {:type "Adw.ApplicationWindow" :origin :library} (:extends template)))
    (is (= "window" (:id template)))
    (is (= ["title"] (map :name (:properties template))))
    (is (= ["Gtk.Label"] (map :type (:children template))))))

(deftest objects-next-to-a-template
  (let [model (model-of "(Gtk.Adjustment :id adjustment)
                         (template T :extends Gtk.Box
                           (Gtk.SpinButton :adjustment adjustment))")]
    (is (= ["Gtk.Adjustment"] (map :type (:objects model))))
    (is (= "T" (:name (:template model))))))

;; --- Templates inside objects ------------------------------------------------

(def ^:private factory
  "(Gtk.ListView
     :factory
       (Gtk.BuilderListItemFactory
         (template Gtk.ListItem
           (Gtk.Label :id label))))")

(deftest a-template-inside-an-object
  (let [model (model-of factory)
        view (first (:objects model))
        factory-object (:value (first (:properties view)))
        template (first (:templates factory-object))]
    (is (= :template (:kind template)))
    (is (= "Gtk.ListItem" (:name template)))
    (is (nil? (:extends template)))
    (is (nil? (:template model)))))

(deftest a-nested-template-is-a-separate-document
  ;; the same id may be used outside and inside, and neither sees the other
  (is (some? (:model (analyze-source
                      (str "(Gtk.Box :id label " factory ")")))))
  (let [errors (errors-of "(Gtk.Box
                             (Gtk.Thing (template T (Gtk.Label :id inner)))
                             (Gtk.Label :label (bind inner.text)))")]
    (is (= [:unknown-id] (mapv :kind errors)))
    (is (= "inner" (:name (first errors))))))

(deftest only-one-template-at-the-top-level
  (let [errors (errors-of "(template A :extends Gtk.Box)\n(template B :extends Gtk.Box)")
        error (first errors)]
    (is (= 1 (count errors)))
    (is (= :multiple-templates (:kind error)))
    (is (= 1 (:start-line (:first-span error))))
    (is (= 2 (:start-line (:span error))))))

(deftest a-file-may-have-no-template
  (is (some? (:model (analyze-source "(Gtk.Window)")))))

;; --- Type names ---------------------------------------------------------------

(deftest the-two-spellings-of-a-type-name
  (let [objects (:objects (model-of "(Gtk.Box)\n(app/ConcessioPermissions)"))]
    (is (= [{:type "Gtk.Box" :origin :library}
            {:type "ConcessioPermissions" :origin :app}]
           (map #(select-keys % [:type :origin]) objects)))))

(deftest invalid-type-names
  (doseq [name ["Box" "Gtk." ".Box" "Gtk.Box.Extra" "app/" "app/a.b"
                "Foo/Bar" "Concessio/Permissions" "app/Foo/Bar"]]
    (let [errors (errors-of (str "(" name ")"))
          error (first errors)]
      (is (= :invalid-type-name (:kind error)) name)
      (is (= name (:name error)) name)
      (is (= :object (:where error)) name)
      (is (= [1 2 1 (+ 2 (count name))] (location (:span error))) name))))

(deftest callback-and-type-are-ordinary-names
  ;; they are not special: they are objects with an unknown type name, like
  ;; any other
  (doseq [[source name] [["(callback save_file)" "callback"]
                         ["(type MyWidget)" "type"]]]
    (let [errors (errors-of source)]
      (is (= [:invalid-type-name :unexpected-form] (mapv :kind errors)) source)
      (is (= name (:name (first errors))) source))))

(deftest a-bad-type-name-does-not-hide-the-problems-inside
  (is (= [:invalid-type-name :missing-value] (kinds-of "(Box :spacing)")))
  (is (= [:invalid-type-name :invalid-type-name]
         (kinds-of "(Gtk.Box (Label))\n(Box)"))))

(deftest type-names-in-a-property-value-and-a-relation
  (is (= :invalid-type-name (:kind (first-error "(Gtk.Box :child (Label))"))))
  (is (= :invalid-type-name (:kind (first-error "(Gtk.Box (:top (Label)))")))))

(deftest extends-uses-the-same-spellings
  (is (= {:type "Adw.ApplicationWindow" :origin :library}
         (:extends (:template (model-of "(template T :extends Adw.ApplicationWindow)")))))
  (is (= {:type "BaseWindow" :origin :app}
         (:extends (:template (model-of "(template T :extends app/BaseWindow)")))))
  (let [error (first-error "(template T :extends Window)")]
    (is (= :invalid-type-name (:kind error)))
    (is (= :extends (:where error)))
    (is (= "Window" (:name error)))))

(deftest template-names
  (is (= :app (:origin (:template (model-of "(template MainWindow)")))))
  (is (= :app (:origin (:template (model-of "(template Main-Window_2)")))))
  (is (= :library (:origin (:template (model-of "(template Gtk.ListItem)")))))
  (doseq [name ["app/MainWindow" "a/b" "Gtk." "a.b.c"]]
    (let [error (first-error (str "(template " name ")"))]
      (is (= :invalid-type-name (:kind error)) name)
      (is (= :template-name (:where error)) name))))

;; --- Declaring GTK --------------------------------------------------------------

(deftest gtk-must-be-declared
  (doseq [[source line column] [["(Gtk.Window)" 1 1]
                                ["(using Adw 1)\n(Gtk.Window)" 2 1]
                                ["(template T :extends Gtk.Box)" 1 1]
                                ["; a comment\n  (Gtk.Window)" 2 3]]]
    (let [errors (:errors (analyze-raw source))
          error (first errors)]
      (is (= [:missing-using] (mapv :kind errors)) source)
      (is (= "Gtk" (:library error)) source)
      (is (= "(using Gtk 4.0)" (:usage error)) source)
      (is (= [line column] ((juxt :start-line :start-column) (:span error)))
          source))))

(deftest files-without-objects-need-no-using
  (doseq [source ["" "; only a comment" "(using Adw 1)"]]
    (is (some? (:model (analyze-raw source))) source)))

(deftest gtk-may-be-declared-anywhere-in-the-file
  (is (some? (:model (analyze-raw "(using Adw 1)\n(Gtk.Window)\n(using Gtk 4.0)")))))

(deftest a-broken-using-form-is-the-only-complaint
  (is (= [:malformed-form] (mapv :kind (:errors (analyze-raw "(using Gtk)\n(Gtk.Window)"))))))

(deftest the-missing-using-comes-with-the-other-structure-errors
  (is (= [:missing-using :missing-value]
         (mapv :kind (:errors (analyze-raw "(Gtk.Box :a)"))))))

(deftest callbacks-need-no-declaration
  (let [model (model-of "(Gtk.Button (on clicked any_name_at_all))")
        signal (first (:signals (first (:objects model))))]
    (is (= "any_name_at_all" (:callback signal)))))

;; --- Structure errors --------------------------------------------------------

(deftest unexpected-things-at-the-top-level
  (doseq [[source found] [["42" :integer]
                          ["\"text\"" :string]
                          ["[a]" :vector]
                          ["{:a 1}" :map]
                          [":keyword" :keyword]
                          ["sym" :symbol]
                          ["(:top (Gtk.Box))" :relation]]]
    (let [error (first-error source)]
      (is (= :unexpected-form (:kind error)) source)
      (is (= found (:found error)) source)
      (is (= :top-level (:where error)) source))))

(deftest invalid-lists
  (doseq [[source problem found] [["()" :empty nil]
                                  ["(\"a\")" :bad-head :string]
                                  ["(1 2)" :bad-head :integer]
                                  ["(Gtk.Box ())" :empty nil]
                                  ["(Gtk.Box :a ())" :empty nil]]]
    (let [error (first-error source)]
      (is (= :invalid-list (:kind error)) source)
      (is (= problem (:problem error)) source)
      (is (= found (:found error)) source))))

(deftest forms-in-the-wrong-place
  (doseq [[source form] [["(using Gtk 4.0)\n(Gtk.Box (using Adw 1))" "using"]
                         ["(on clicked f)" "on"]
                         ["(tag x)" "tag"]
                         ["(Gtk.Box :a (tag x))" "tag"]
                         ["(Gtk.Box (:top (tag x)))" "tag"]
                         ["(_ \"x\")" "_"]
                         ["(bind a.b)" "bind"]
                         ["(Gtk.Box (_ \"x\"))" "_"]
                         ["(Gtk.Box (bind a.b))" "bind"]
                         ["(Gtk.Box :a (on clicked f))" "on"]
                         ["(Gtk.Box :a (template T))" "template"]
                         ["(Gtk.Box (:top (on clicked f)))" "on"]]]
    (let [error (first-error source)]
      (is (= :misplaced-form (:kind error)) source)
      (is (= form (:form error)) source))))

(deftest a-keyword-without-a-value
  (doseq [source ["(Gtk.Box :b)" "(Gtk.Box :b :c 1)" "(Gtk.Box (tag x :b))" "(Gtk.Box :id)" "(Gtk.Box :id :b 1)"]]
    (let [error (first-error source)]
      (is (= :missing-value (:kind error)) source)))
  (is (= "spacing" (:keyword (first-error "(Gtk.Box :spacing)"))))
  (is (= 1 (count (errors-of "(Gtk.Box :b :c 1)")))))

(deftest values-of-the-wrong-type
  (let [error (first-error "(Gtk.Label :id \"x\")")]
    (is (= :wrong-value-type (:kind error)))
    (is (= ":id" (:what error)))
    (is (= :symbol (:expected error)))
    (is (= :string (:found error))))
  (let [error (first-error "(Gtk.Button (on clicked f :after 1))")]
    (is (= :wrong-value-type (:kind error)))
    (is (= ":after" (:what error)))
    (is (= :boolean (:expected error))))
  (is (= :wrong-value-type (:kind (first-error "(template T :extends \"Gtk.Box\")")))))

(deftest unknown-options
  (let [error (first-error "(Gtk.Button (on clicked f :afte true))")]
    (is (= :unknown-option (:kind error)))
    (is (= "on" (:form error)))
    (is (= "afte" (:option error)))
    (is (= ["after" "object" "swapped"] (:allowed error)))
    (is (= "after" (:suggestion error))))
  (let [error (first-error "(Gtk.Label :label (_ \"x\" :contex \"m\"))")]
    (is (= "_" (:form error)))
    (is (= "context" (:suggestion error)))))

(deftest maps-are-not-supported-yet
  (doseq [source ["(Gtk.Box :b {:c 1})" "(Gtk.Box {:c 1})" "(Gtk.Box :b [{:c 1}])"]]
    (is (= [:map-not-supported] (kinds-of source)) source)))

(deftest unexpected-things-inside-forms
  (doseq [[source where] [["(Gtk.Box \"text\")" :object]
                          ["(Gtk.Box 1)" :object]
                          ["(Gtk.Box (:top \"x\"))" :relation]
                          ["(Gtk.Box (tag x [a]))" :tag]
                          ["(Gtk.Box (tag x (Gtk.Label)))" :tag]
                          ["(Gtk.Box (tag x nil))" :tag]
                          ["(Gtk.Box :b [:c])" :value]
                          ["(Gtk.Box :b (:c))" :value]
                          ["(Gtk.Box (on clicked f 1))" :options]]]
    (let [error (first-error source)]
      (is (= :unexpected-form (:kind error)) source)
      (is (= where (:where error)) source))))

(deftest malformed-signals-sets-bindings-and-translations
  (doseq [[source form] [["(Gtk.Box (on clicked))" "on"]
                         ["(Gtk.Box (on \"x\" f))" "on"]
                         ["(Gtk.Box (on clicked \"f\"))" "on"]
                         ["(Gtk.Box (tag))" "tag"]
                         ["(Gtk.Box (tag \"x\"))" "tag"]
                         ["(Gtk.Box (tag :a 1))" "tag"]
                         ["(Gtk.Box :b (bind x))" "bind"]
                         ["(Gtk.Box :b (bind a.b c.d))" "bind"]
                         ["(Gtk.Box :b (bind \"a.b\"))" "bind"]
                         ["(Gtk.Box :b (_ 1))" "_"]
                         ["(Gtk.Box :b (_))" "_"]
                         ["(template)" "template"]
                         ["(template \"T\")" "template"]]]
    (let [error (first-error source)]
      (is (= :malformed-form (:kind error)) source)
      (is (= form (:form error)) source))))

(deftest the-same-id-twice
  (let [errors (errors-of "(Gtk.Box\n  (Gtk.Label :id a)\n  (Gtk.Label :id a))")
        error (first errors)]
    (is (= 1 (count errors)))
    (is (= :duplicate-id (:kind error)))
    (is (= "a" (:id error)))
    (is (= 2 (:start-line (:first-span error))))
    (is (= 3 (:start-line (:span error))))))

(deftest template-cannot-be-an-id
  (let [errors (errors-of "(Gtk.Box (Gtk.Label :id template))")
        error (first errors)]
    (is (= [:reserved-id] (mapv :kind errors)))
    (is (= "template" (:id error)))
    (is (= [1 25 1 33] (location (:span error)))))
  ;; other ids that merely contain the word are fine
  (is (some? (:model (analyze-source "(Gtk.Label :id my-template)")))))

(deftest binding-to-another-object-in-the-file
  (let [model (model-of "(Gtk.Box
                           (Gtk.Entry :id search-entry)
                           (Gtk.Label :label (bind search-entry.text)))")
        label (second (:children (first (:objects model))))]
    (is (= {:kind :binding :source "search-entry" :property "text"}
           (:value (first (:properties label))))))
  ;; ids may be used before the object they name
  (is (some? (:model (analyze-source
                      "(Gtk.Box (Gtk.Label :label (bind later.text)) (Gtk.Entry :id later))"))))
  (is (= [:unknown-id]
         (kinds-of "(Gtk.Box (Gtk.Label :label (bind latr.text)) (Gtk.Entry :id later))"))))

(deftest the-same-property-twice
  (let [errors (errors-of "(Gtk.Box\n  :spacing 1\n  :spacing 2)")
        error (first errors)]
    (is (= 1 (count errors)))
    (is (= :duplicate-property (:kind error)))
    (is (= "spacing" (:name error)))
    (is (= 2 (:start-line (:first-span error))))
    (is (= 3 (:start-line (:span error)))))
  (is (= [:duplicate-property] (kinds-of "(Gtk.Label :id a :id b)"))))

(deftest invalid-tag-names
  (doseq [name ["a/b" "a.b" "1a" "app/x" "a:b"]]
    (let [error (first-error (str "(Gtk.Box (tag " name "))"))]
      (is (= :invalid-tag-name (:kind error)) name)
      (is (= name (:name error)) name))))

(deftest the-same-attribute-twice
  (let [errors (errors-of "(Gtk.Box (tag setter\n  :object a\n  :object b))")
        error (first errors)]
    (is (= [:duplicate-attribute] (mapv :kind errors)))
    (is (= "object" (:name error)))
    (is (= 2 (:start-line (:first-span error))))
    (is (= 3 (:start-line (:span error))))))

(deftest attribute-values-must-be-simple
  (doseq [source ["(Gtk.Box (tag x :a [1]))" "(Gtk.Box (tag x :a (Gtk.Label)))"
                  "(Gtk.Box (tag x :a nil))"]]
    (let [error (first-error source)]
      (is (= :wrong-value-type (:kind error)) source)
      (is (= ":a" (:what error)) source)
      (is (= :scalar (:expected error)) source))))

(deftest maps-are-not-tag-content
  (is (= [:map-not-supported] (kinds-of "(Gtk.Box (tag x {:a 1}))"))))

(deftest forms-in-tag-content
  (is (= :misplaced-form (:kind (first-error "(Gtk.Box (tag x (on clicked f)))"))))
  (is (= :misplaced-form (:kind (first-error "(Gtk.Box (tag x (bind a.b)))")))))


;; --- Shorthand forms --------------------------------------------------------------

(defn- properties-of
  "The properties of the first object in `source`, as [name value] pairs."
  [source]
  (mapv (juxt :name (comp :value :value))
        (:properties (first (:objects (model-of source))))))

(deftest margins-for-every-side
  (is (= [["margin-top" 12] ["margin-bottom" 12] ["margin-start" 12] ["margin-end" 12]]
         (properties-of "(Gtk.Box (margins :all 12))"))))

(deftest margins-for-the-axes
  (is (= [["margin-top" 4] ["margin-bottom" 4] ["margin-start" 8] ["margin-end" 8]]
         (properties-of "(Gtk.Box (margins :inline 8 :block 4))"))))

(deftest margins-for-single-sides
  (is (= [["margin-top" 1] ["margin-end" 4]]
         (properties-of "(Gtk.Box (margins :end 4 :top 1))")))
  (is (= [["margin-top" 1] ["margin-bottom" 2] ["margin-start" 3] ["margin-end" 4]]
         (properties-of "(Gtk.Box (margins :top 1 :bottom 2 :start 3 :end 4))"))))

(deftest the-more-specific-margin-wins
  (let [expected [["margin-top" 24] ["margin-bottom" 12] ["margin-start" 12] ["margin-end" 12]]]
    (is (= expected (properties-of "(Gtk.Box (margins :all 12 :top 24))")))
    ;; the order of the options does not matter
    (is (= expected (properties-of "(Gtk.Box (margins :top 24 :all 12))"))))
  (is (= [["margin-top" 1] ["margin-bottom" 1] ["margin-start" 3] ["margin-end" 2]]
         (properties-of "(Gtk.Box (margins :all 1 :inline 2 :start 3))"))))

(deftest margins-sit-among-the-other-properties
  (let [box (first (:objects (model-of "(Gtk.Box :spacing 3 (margins :all 1) (Gtk.Label) :homogeneous true)")))]
    (is (= ["spacing" "margin-top" "margin-bottom" "margin-start" "margin-end" "homogeneous"]
           (map :name (:properties box))))
    (is (= ["Gtk.Label"] (map :type (:children box))))))

(deftest margins-in-a-template
  (is (= 4 (count (:properties (:template (model-of "(template T :extends Gtk.Box (margins :all 1))")))))))

(deftest a-generated-margin-points-at-the-option-that-set-it
  (let [result (analyze-source "(Gtk.Box (margins :all 12 :top 24))")
        by-name (into {} (map (juxt :name identity))
                      (:properties (first (:objects (:model result)))))]
    (is (= [1 27 1 34] (location (:span (by-name "margin-top")))))
    (is (= [1 19 1 26] (location (:span (by-name "margin-bottom")))))
    (is (= "margins" (:from (by-name "margin-top"))))))

(deftest margin-option-errors
  (let [error (first-error "(Gtk.Box (margins :tp 1))")]
    (is (= :unknown-option (:kind error)))
    (is (= "margins" (:form error)))
    (is (= ["all" "block" "bottom" "end" "inline" "start" "top"] (:allowed error)))
    (is (= "top" (:suggestion error))))
  (doseq [source ["(Gtk.Box (margins :all \"12\"))" "(Gtk.Box (margins :all 1.5))"
                  "(Gtk.Box (margins :all twelve))"]]
    (let [error (first-error source)]
      (is (= :wrong-value-type (:kind error)) source)
      (is (= ":all" (:what error)) source)
      (is (= :integer (:expected error)) source)))
  (is (= :missing-value (:kind (first-error "(Gtk.Box (margins :all))"))))
  (is (= :malformed-form (:kind (first-error "(Gtk.Box (margins))"))))
  (is (= "(margins :all 12)" (:usage (first-error "(Gtk.Box (margins))"))))
  (is (= :unexpected-form (:kind (first-error "(Gtk.Box (margins 12))")))))

(deftest the-same-margin-option-twice
  (let [errors (errors-of "(Gtk.Box (margins :all 1 :all 2))")
        error (first errors)]
    (is (= [:duplicate-option] (mapv :kind errors)))
    (is (= "margins" (:form error)))
    (is (= ":all" (:name error)))
    (is (= [1 19 1 23] (location (:first-span error))))))

(deftest a-margin-property-that-clashes-with-margins
  (let [error (first-error "(Gtk.Box :margin-top 4 (margins :all 12))")]
    (is (= :duplicate-property (:kind error)))
    (is (= "margin-top" (:name error)))
    (is (= "margins" (:from error)))
    (is (nil? (:first-from error))))
  (let [error (first-error "(Gtk.Box (margins :all 12) :margin-top 4)")]
    (is (= :duplicate-property (:kind error)))
    (is (= "margins" (:first-from error)))
    (is (nil? (:from error))))
  ;; two shorthand forms can clash too
  (let [error (first-error "(Gtk.Box (margins :top 1) (margins :all 2))")]
    (is (= "margins" (:from error)))
    (is (= "margins" (:first-from error)))))

(deftest shorthand-forms-only-work-inside-objects
  (doseq [[source form] [["(margins :all 1)" "margins"]
                         ["(styles [\"a\"])" "styles"]
                         ["(setters {a.b c})" "setters"]
                         ["(Gtk.Box :a (margins :all 1))" "margins"]
                         ["(Gtk.Box (:top (margins :all 1)))" "margins"]
                         ["(Gtk.Box (tag x (styles [\"a\"])))" "styles"]
                         ["(Gtk.Box :a (setters {a.b c}))" "setters"]]]
    (let [error (first-error source)]
      (is (= :misplaced-form (:kind error)) source)
      (is (= form (:form error)) source))))

(deftest styles-expand-to-the-style-tag
  (let [model (model-of "(Gtk.Label (styles [\"suggested-action\" \"pill\"]))")
        style (first (:tags (first (:objects model))))]
    (is (= "style" (:name style)))
    (is (= [] (:attributes style)))
    (is (= ["class" "class"] (map :name (:content style))))
    (is (= [[{:name "name" :value {:kind :string :value "suggested-action"}}]
            [{:name "name" :value {:kind :string :value "pill"}}]]
           (map :attributes (:content style))))))

(deftest styles-and-css-classes-coexist
  (let [label (first (:objects (model-of "(Gtk.Label :css-classes [\"a\"] (styles [\"b\"]))")))]
    (is (= ["css-classes"] (map :name (:properties label))))
    (is (= ["style"] (map :name (:tags label))))))

(deftest styles-errors
  (doseq [source ["(Gtk.Label (styles))" "(Gtk.Label (styles []))"
                  "(Gtk.Label (styles \"a\"))" "(Gtk.Label (styles [\"a\"] [\"b\"]))"]]
    (let [error (first-error source)]
      (is (= :malformed-form (:kind error)) source)
      (is (= "styles" (:form error)) source)))
  (let [errors (errors-of "(Gtk.Label (styles [\"a\" b 1]))")]
    (is (= [:unexpected-form :unexpected-form] (mapv :kind errors)))
    (is (= [:symbol :integer] (mapv :found errors)))
    (is (every? #(= :styles (:where %)) errors))))

(def ^:private breakpoint-parts
  "(Gtk.Box :id box)
   (Gtk.Image :id image)
   (Adw.Breakpoint
     :id breakpoint
     (tag condition \"max-width: 500sp\")
     (setters {box.orientation vertical
               image.icon-size normal}))")

(deftest setters-expand-to-setter-tags
  (let [model (model-of breakpoint-parts)
        breakpoint (nth (:objects model) 2)
        setters (filter #(= "setter" (:name %)) (:tags breakpoint))]
    (is (= ["condition" "setter" "setter"] (map :name (:tags breakpoint))))
    (is (= [[{:name "object" :value {:kind :symbol :value 'box}}
             {:name "property" :value {:kind :symbol :value 'orientation}}]
            [{:name "object" :value {:kind :symbol :value 'image}}
             {:name "property" :value {:kind :symbol :value 'icon-size}}]]
           (map :attributes setters)))
    (is (= [[{:kind :symbol :value 'vertical}] [{:kind :symbol :value 'normal}]]
           (map :content setters)))))

(deftest every-kind-of-setter-value
  (let [model (model-of "(Gtk.Box :id a)
                         (Adw.Breakpoint
                           (setters {a.b \"s\" a.c 1 a.d 1.5 a.e true a.f sym
                                     a.g (_ \"Hi\" :context \"c\")}))")
        setters (:tags (second (:objects model)))]
    (is (= [:string :integer :float :boolean :symbol :translatable]
           (map (comp :kind first :content) setters)))
    (is (= ["b" "c" "d" "e" "f" "g"]
           (map (comp name :value :value second :attributes) setters)
           ))))

(deftest setters-check-the-objects-they-name
  (let [errors (errors-of "(Gtk.Box :id box)\n(Adw.Breakpoint (setters {bax.orientation vertical}))")
        error (first errors)]
    (is (= [:unknown-id] (mapv :kind errors)))
    (is (= "bax" (:name error)))
    (is (= "box" (:suggestion error)))
    ;; the error points at the key the user wrote
    (is (= [2 27 2 42] (location (:span error)))))
  (is (some? (:model (analyze-source
                      "(Adw.Breakpoint (setters {later.x 1}))\n(Gtk.Box :id later)")))))

(deftest setters-errors
  (doseq [source ["(Adw.Breakpoint (setters))" "(Adw.Breakpoint (setters {}))"
                  "(Adw.Breakpoint (setters [a b]))" "(Adw.Breakpoint (setters {a.b c} {d.e f}))"
                  "(Adw.Breakpoint (setters {box vertical}))"
                  "(Adw.Breakpoint (setters {a.b.c 1}))"
                  "(Adw.Breakpoint (setters {\"a.b\" 1}))"
                  "(Adw.Breakpoint (setters {:a 1}))"]]
    (let [error (first-error source)]
      (is (= :malformed-form (:kind error)) source)
      (is (= "setters" (:form error)) source)
      (is (= "(setters {box.orientation vertical})" (:usage error)) source)))
  (let [error (first-error "(Adw.Breakpoint (setters {box.child [x]}))")]
    (is (= :unexpected-form (:kind error)))
    (is (= :vector (:found error)))
    (is (= :setters (:where error))))
  (let [errors (errors-of "(Adw.Breakpoint (setters {box.a 1 box.a 2}))")]
    (is (= [:duplicate-option] (mapv :kind errors)))
    (is (= "setters" (:form (first errors))))
    (is (= "box.a" (:name (first errors))))))


;; --- Menus ------------------------------------------------------------------------

(def ^:private menu-example
  "(menu primary-menu
     (section
       {:label (_ \"Preferences\") :action \"app.preferences\"}
       {:label (_ \"Keyboard Shortcuts\") :action \"win.show-help-overlay\"})
     (section
       {:label (_ \"About\") :action \"app.about\" :icon \"help-about-symbolic\"}))")

(defn- attribute-values
  "The attributes of an item or group, as {name value} with plain values."
  [node]
  (into {} (map (fn [{:keys [name value]}]
                  [name (if (= :translatable (:kind value)) (:text value) (:value value))]))
        (:attributes node)))

(deftest a-menu
  (let [menu (first (:menus (model-of menu-example)))
        sections (:children menu)]
    (is (= :menu (:kind menu)))
    (is (= "primary-menu" (:id menu)))
    (is (= [:section :section] (map :kind sections)))
    (is (= [2 1] (map (comp count :children) sections)))
    (is (= {"label" "Preferences" "action" "app.preferences"}
           (attribute-values (first (:children (first sections))))))
    (is (= {"label" "About" "action" "app.about" "icon" "help-about-symbolic"}
           (attribute-values (first (:children (second sections))))))))

(deftest menu-attribute-values
  (let [item (first (:children (first (:menus (model-of
              "(menu m {:label (_ \"Hi\" :context \"c\" :comments \"d\") :n 1 :f 1.5 :b true :s sym})")))))
        by-name (into {} (map (juxt :name :value)) (:attributes item))]
    (is (= {:kind :translatable :text "Hi" :context "c" :comments "d"}
           (select-keys (by-name "label") [:kind :text :context :comments])))
    (is (= [:integer :float :boolean :symbol]
           (map (comp :kind by-name) ["n" "f" "b" "s"])))))

(deftest sections-and-submenus-have-their-own-attributes
  (let [menu (first (:menus (model-of
              "(menu m
                 (submenu :label (_ \"Sort\") :icon \"view-sort\"
                   {:label (_ \"By Name\") :action \"win.sort\"}
                   (section {:label \"Nested\"})))")))
        submenu (first (:children menu))]
    (is (= :submenu (:kind submenu)))
    (is (= {"label" "Sort" "icon" "view-sort"} (attribute-values submenu)))
    (is (= [:item :section] (map :kind (:children submenu))))))

(deftest items-may-sit-directly-in-a-menu
  (is (= [:item :item]
         (map :kind (:children (first (:menus (model-of "(menu m {:label \"a\"} {:label \"b\"})"))))))))

(deftest an-empty-menu-is-allowed
  (is (= [] (:children (first (:menus (model-of "(menu m)")))))))

(deftest several-menus
  (is (= ["a" "b"] (map :id (:menus (model-of "(menu a)\n(menu b)"))))))

(deftest menu-source-spans
  (let [result (analyze-source "(menu m\n  (section\n    {:label \"x\"}))")
        menu (first (:menus (:model result)))
        section (first (:children menu))
        item (first (:children section))]
    (is (= [1 1 3 19] (location (:span menu))))
    (is (= [2 3 3 18] (location (:span section))))
    (is (= [3 5 3 17] (location (:span item))))))

(deftest a-menu-registers-its-id
  (let [errors (errors-of "(menu a)\n(Gtk.Box :id a)")]
    (is (= [:duplicate-id] (mapv :kind errors)))
    (is (= "a" (:id (first errors)))))
  (is (= [:duplicate-id] (kinds-of "(menu a)\n(menu a)")))
  (is (= [:reserved-id] (kinds-of "(menu template)"))))

(deftest a-file-with-a-menu-needs-gtk
  (let [errors (:errors (analyze-raw "(menu m {:label \"x\"})"))]
    (is (= [:missing-using] (mapv :kind errors)))))

(deftest menus-only-work-at-the-top-level
  (doseq [source ["(Gtk.Box (menu m))" "(Gtk.Box :a (menu m))" "(Gtk.Box (:top (menu m)))"
                  "(Gtk.Box (tag x (menu m)))"]]
    (let [error (first-error source)]
      (is (= :misplaced-form (:kind error)) source)
      (is (= "menu" (:form error)) source))))

(deftest section-and-submenu-are-ordinary-names-outside-a-menu
  (is (= [:invalid-type-name :map-not-supported] (kinds-of "(section {:a 1})")))
  (is (= "submenu" (:name (first-error "(Gtk.Box (submenu))")))))

(deftest malformed-menus
  (doseq [source ["(menu)" "(menu \"m\")" "(menu :m)" "(menu 1)"]]
    (let [error (first-error source)]
      (is (= :malformed-form (:kind error)) source)
      (is (= "menu" (:form error)) source)))
  (let [error (first-error "(menu m (section {}))")]
    (is (= :malformed-form (:kind error)))
    (is (= "menu item" (:form error)))
    (is (= "{:label \"Open\" :action \"app.open\"}" (:usage error)))))

(deftest unexpected-things-in-a-menu
  (doseq [source ["(menu m \"x\")" "(menu m 1)" "(menu m [a])" "(menu m sym)"
                  "(menu m (item {:label \"x\"}))" "(menu m (Gtk.Box))"
                  "(menu m (section \"x\"))" "(menu m (section (Gtk.Box)))"]]
    (let [error (first-error source)]
      (is (= :unexpected-form (:kind error)) source)
      (is (= :menu (:where error)) source))))

(deftest a-menu-has-no-attributes-of-its-own
  ;; the keyword and its value are reported once, not twice
  (let [errors (errors-of "(menu m :label \"x\" {:label \"y\"})")]
    (is (= [:unexpected-form] (mapv :kind errors)))
    (is (= :keyword (:found (first errors))))
    (is (= :menu (:where (first errors))))))

(deftest menu-item-key-and-value-problems
  (let [error (first-error "(menu m {\"label\" \"x\"})")]
    (is (= :unexpected-form (:kind error)))
    (is (= :menu-item (:where error)))
    (is (= :string (:found error))))
  (doseq [[source found] [["(menu m {:label [a]})" :vector]
                          ["(menu m {:label {:a 1}})" :map]
                          ["(menu m {:label nil})" :nil]
                          ["(menu m {:label (Gtk.Box)})" :list]]]
    (let [error (first-error source)]
      (is (= :wrong-value-type (:kind error)) source)
      (is (= ":label" (:what error)) source)
      (is (= :menu-value (:expected error)) source)
      (is (= found (:found error)) source))))

(deftest the-same-menu-attribute-twice
  (doseq [[source in] [["(menu m {:label \"a\" :label \"b\"})" "menu item"]
                       ["(menu m (section :label \"a\" :label \"b\"))" "section"]
                       ["(menu m (submenu :label \"a\" :label \"b\"))" "submenu"]]]
    (let [errors (errors-of source)
          error (first errors)]
      (is (= [:duplicate-attribute] (mapv :kind errors)) source)
      (is (= "label" (:name error)) source)
      (is (= in (:in error)) source))))

(deftest a-section-keyword-without-a-value
  (is (= [:missing-value] (kinds-of "(menu m (section :label))")))
  (is (= [:missing-value] (kinds-of "(menu m (submenu :label :icon \"x\"))"))))

(deftest tags-report-where-a-duplicate-attribute-is
  (is (= "tag" (:in (first-error "(Gtk.Box (tag x :a 1 :a 2))")))))

;; --- Reference errors ----------------------------------------------------------

(deftest unknown-ids
  (doseq [[source via] [["(Gtk.Label :label (bind layuot.text))\n(Gtk.Box :id layout)" "layuot"]
                        ["(Gtk.Box (on clicked f :object nobody))" "nobody"]
                        ["(Gtk.Label :label (bind nobody.text))" "nobody"]]]
    (let [errors (errors-of source)]
      (is (= [:unknown-id] (mapv :kind errors)) source)
      (is (= via (:name (first errors))) source)))
  (is (= "layout" (:suggestion (first-error "(Gtk.Box :id layout (Gtk.Label :label (bind layuot.text)))")))))

(deftest ids-declared-after-they-are-used
  (is (some? (:model (analyze-source "(Gtk.Box (Gtk.Label :label (bind later.text)) (Gtk.Label :id later))")))))

(deftest template-in-a-binding
  ;; fine inside a template, an error when there is none
  (is (some? (:model (analyze-source
                      "(template T :extends Gtk.Box (Gtk.Label :label (bind template.x)))"))))
  (let [error (first-error "(Gtk.Label :label (bind template.x))")]
    (is (= :unknown-id (:kind error)))
    (is (= "template" (:name error)))))

;; --- Reporting -----------------------------------------------------------------

(deftest all-independent-errors-are-collected
  (is (= [:missing-value :duplicate-property :unexpected-form]
         (kinds-of "(Gtk.Box :b)\n(Gtk.Box :d 1 :d 2)\n42"))))

(deftest errors-come-in-source-order
  (let [errors (errors-of "(Gtk.Box (:top 1))\n(Gtk.Box :c)\n(Gtk.Box \"x\")")]
    (is (= [1 2 3] (mapv (comp :start-line :span) errors)))))

(deftest reference-errors-wait-until-the-structure-is-clean
  ;; the undeclared callback and unknown id are not reported while there is
  ;; a structure error, because they may only be a consequence of it
  (let [source "(Gtk.Box :a (on clicked nothing) (Gtk.Label :label (bind nobody.x)))\n(Gtk.Box :d)"]
    (is (= [:misplaced-form :missing-value] (kinds-of source))))
  (is (= [:unknown-id]
         (kinds-of "(Gtk.Button (on clicked nothing) :label (bind nobody.x))"))))

;; --- Spans ----------------------------------------------------------------------

(deftest the-model-points-back-at-the-source
  (let [result (analyze-source "(Gtk.Box\n  :spacing 12\n  (Gtk.Label))")
        box (first (:objects (:model result)))
        property (first (:properties box))
        label (first (:children box))]
    (is (= [1 1 3 15] (location (:span box))))
    (is (= [2 3 2 14] (location (:span property))))
    (is (= [2 3 2 11] (location (:name-span property))))
    (is (= [3 3 3 14] (location (:span label))))))

;; --- The complete example from the spec ------------------------------------------

(def ^:private spec-example
  "(using Gtk 4.0)
(using Adw 1)

(template PermissionsWindow
  :extends Adw.ApplicationWindow

  :title (_ \"Permissions\")
  :default-width 720
  :default-height 560

  (Adw.ToolbarView
    (:top
      (Adw.HeaderBar
        :show-title true))

    :content
      (Adw.Clamp
        :maximum-size 600

        (Gtk.Box
          :orientation vertical
          :spacing 18

          (Gtk.Label
            :label (_ \"File permissions\")
            :styles [title-1]
            :xalign 0)

          (Gtk.Label
            :label (bind template.file_path)
            :ellipsize end)

          (app/ConcessioPermissions
            :id permissions
            :permissions (bind template.permissions))

          (Gtk.Button
            :label (_ \"Apply\")
            :action-name \"win.apply\"))))

  (on close-request window_close_request))")

(deftest the-complete-example-from-the-spec
  (let [model (model-of spec-example)
        template (:template model)]
    (is (= ["Gtk" "Adw"] (map :library (:usings model))))
    (is (= "PermissionsWindow" (:name template)))
    (is (= :app (:origin template)))
    (is (= ["title" "default-width" "default-height"]
           (map :name (:properties template))))
    (is (= [{:kind :signal :name "close-request"
             :callback "window_close_request" :options {}}]
           (:signals template)))
    (let [toolbar (first (:children template))
          header (first (:children (first (:relations toolbar))))
          clamp (:value (first (:properties toolbar)))
          box (first (:children clamp))
          custom (nth (:children box) 2)]
      (is (= "Adw.ToolbarView" (:type toolbar)))
      (is (= "top" (:name (first (:relations toolbar)))))
      (is (= "Adw.HeaderBar" (:type header)))
      (is (= "Adw.Clamp" (:type clamp)))
      (is (= ["Gtk.Label" "Gtk.Label" "ConcessioPermissions" "Gtk.Button"]
             (map :type (:children box))))
      (is (= :app (:origin custom)))
      (is (= :library (:origin header))))))

(deftest the-complete-example-has-no-errors
  (is (nil? (:errors (analyze-source spec-example)))))
