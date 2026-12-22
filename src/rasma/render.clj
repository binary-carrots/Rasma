(ns rasma.render
  "Turns error data (see rasma.errors) and the source text into a message
  for people to read."
  (:require [clojure.string :as string]))

(def ^:private width 80)

(defn- code-points
  "The characters of `text` as one-character strings, so that an emoji
  counts once. This matches how the reader counts columns."
  [text]
  (re-seq #"(?s)." text))

(defn- source-lines
  "Splits on the same line breaks the reader counts: \\n, \\r\\n and \\r."
  [source]
  (string/split source #"\r\n|\n|\r" -1))

(defn- plural
  [number noun]
  (str number " " noun (when (not= number 1) "s")))

(defn- header
  [title file]
  (let [left (str "-- " title " ")
        right (when file (str " " file))
        dashes (apply str (repeat (max 3 (- width
                                            (count left)
                                            (count right)))
                                  "-"))]
    (str left dashes right)))

(defn- excerpt
  "Shows the source line a span starts on, with carets under the span.
  A span that continues on later lines is underlined to the end of its
  first line. Tabs in the source line are copied into the padding, so the
  carets stay under the right characters."
  [lines span]
  (let [line-number (:start-line span)
        line (get lines (dec line-number) "")
        characters (code-points line)
        start-column (:start-column span)
        end-column (if (= (:end-line span) line-number)
                     (:end-column span)
                     (inc (count characters)))
        before (take (dec start-column) characters)
        padding (str (apply str (map #(if (= % "\t") "\t" " ") before))
                     (apply str (repeat (- (dec start-column) (count before))
                                        " ")))
        carets (apply str (repeat (max 1 (- end-column start-column)) "^"))
        gutter (str line-number "| ")
        blank-gutter (apply str (repeat (count gutter) " "))]
    (str gutter line "\n" blank-gutter padding carets)))

(def ^:private openers
  {:list "(" :vector "[" :map "{"})

;; Each method returns {:title "..." :parts [...]}. A part is either a
;; paragraph (a string) or [:excerpt span], which shows the source.
(defmulti ^:private describe :kind)

(defmethod describe :invalid-keyword
  [{:keys [span reason character]}]
  {:title "INVALID KEYWORD"
   :parts
   (case reason
     :empty
     ["I found a colon with no name after it:"
      [:excerpt span]
      "A keyword is a colon followed by a name, like `:title`."]

     :double-colon
     ["I found a keyword that starts with two colons:"
      [:excerpt span]
      "A keyword has a single colon, like `:title`."]

     :bad-start
     [(str "A keyword name must start with a letter, but this one starts with `"
           character "`:")
      [:excerpt span]
      "Keyword names start with a letter and continue with letters, digits, `-` and `_`."]

     :bad-character
     (cond-> [(str "I found a character that is not allowed in a keyword: `"
                   character "`")
              [:excerpt span]
              "Keyword names can only contain letters, digits, `-` and `_`."]
       (= character ".")
       (conj "Dots are for type names like `Gtk.Label`, not for keyword names."))

     ["I found a keyword I do not understand:"
      [:excerpt span]])})

(defmethod describe :integer-out-of-range
  [{:keys [span]}]
  {:title "INTEGER OUT OF RANGE"
   :parts ["This number is too large for me to represent:"
           [:excerpt span]
           "Integers must fit in 64 bits, so they go from -9223372036854775808 to 9223372036854775807."]})

(defmethod describe :float-out-of-range
  [{:keys [span direction]}]
  {:title "FLOAT OUT OF RANGE"
   :parts (if (= direction :too-small)
            ["This number is so close to zero that it would silently become 0.0:"
             [:excerpt span]
             "If you meant zero, write `0.0`."]
            ["This number is too large for me to represent as a float:"
             [:excerpt span]
             "Floats go up to about 1.8e308."])})

(defmethod describe :unclosed-string
  [{:keys [span]}]
  {:title "UNCLOSED STRING"
   :parts ["I found the start of a string, but I never found the end:"
           [:excerpt span]
           "A string must end with a `\"` on the same line. To put a line break inside a string, write `\\n`."]})

(defmethod describe :invalid-escape
  [{:keys [span character]}]
  {:title "INVALID ESCAPE"
   :parts [(str "I do not know the escape `\\" character "`:")
           [:excerpt span]
           "These are the escapes I understand: `\\\"`, `\\\\`, `\\n` and `\\t`. To write a backslash, use `\\\\`."]})

(defmethod describe :unclosed-collection
  [{:keys [span collection opener expected]}]
  (let [word (name collection)]
    {:title (str "UNCLOSED " (string/upper-case word))
     :parts [(str "I found the start of a " word
                  ", but I never found the closing `" expected "`:")
             [:excerpt span]
             (str "Every `" opener "` needs a matching `" expected
                  "` after it. Check where this " word " should end.")]}))

(defmethod describe :unexpected-closer
  [{:keys [span character]}]
  {:title "UNEXPECTED CLOSING BRACKET"
   :parts [(str "I found a `" character "` that does not close anything:")
           [:excerpt span]
           (str "Every closing bracket needs a matching opening bracket before it. "
                "Maybe there is one `" character "` too many?")]})

(defmethod describe :mismatched-closer
  [{:keys [span collection opener-span expected found]}]
  {:title "MISMATCHED BRACKET"
   :parts [(str "I was reading a " (name collection) " that starts here:")
           [:excerpt opener-span]
           (str "I expected it to end with `" expected "`, but I found `"
                found "`:")
           [:excerpt span]
           (str "A `" (openers collection) "` must be closed by `" expected
                "`.")]})

(defmethod describe :odd-map
  [{:keys [span count]}]
  {:title "INCOMPLETE MAP"
   :parts [(str "A map needs a value for every key, but this map has "
                (plural count "form") ":")
           [:excerpt span]
           "Keys and values come in pairs, like `{:a 1 :b 2}`. Is a value missing, or is there an extra key?"]})

(defmethod describe :unsupported-syntax
  [{:keys [span character]}]
  {:title "UNSUPPORTED SYNTAX"
   :parts [(str "I found a `" character "`, which Rasma does not support:")
           [:excerpt span]
           (case character
             "#" "Rasma has no sets, tagged literals or `#_` discards."
             "\\" "Rasma has no character literals. Use a string instead."
             "^" "Rasma has no metadata."
             "Rasma does not use this syntax.")]})

;; --- Analyzer errors ---------------------------------------------------------

(def ^:private node-phrases
  {:string "a string" :integer "an integer" :float "a float"
   :boolean "a boolean" :nil "nil" :symbol "a symbol" :keyword "a keyword"
   :vector "a vector" :map "a map" :list "a list" :relation "a relation"})

(defn- phrase
  [kind]
  (get node-phrases kind "something I do not recognize"))

(def ^:private expected-phrases
  {:symbol "a symbol" :string "a string" :boolean "`true` or `false`"
   :integer "an integer"
   :scalar "a string, a number, `true`, `false` or a symbol"
   :menu-value "a string, a number, `true`, `false`, a symbol or `(_ \"text\")`"})

(defn- join-and
  "Joins `items` as a list in prose: \"a\", \"a and b\", \"a, b and c\"."
  [items]
  (if (<= (count items) 1)
    (str (first items))
    (str (string/join ", " (butlast items)) " and " (last items))))

(defn- did-you-mean
  [suggestion]
  (when suggestion
    (str "Did you mean `" suggestion "`?")))

(defmethod describe :malformed-form
  [{:keys [span form usage]}]
  {:title (str "MALFORMED " (string/upper-case form) " FORM")
   :parts [(str "I could not make sense of this `" form "` form:")
           [:excerpt span]
           (str "It should look like this: `" usage "`")]})

(defmethod describe :misplaced-form
  [{:keys [span form]}]
  {:title "MISPLACED FORM"
   :parts [(str "I found a `" form "` form where it is not allowed:")
           [:excerpt span]
           (str "A `" form "` form can only be used "
                (case form
                  ("using" "menu") "at the top level of a file."
                  ("on" "tag" "margins" "setters" "styles")
                  "directly inside an object or a template."
                  ("_" "bind") "as the value of a property."
                  "template" "at the top level of a file, or directly inside an object."
                  "somewhere else.")) ]})

(def ^:private where-phrases
  {:top-level ["at the top level of a file"
               "Here I expect declarations like `(using Gtk 4.0)`, a `(template ...)`, or objects like `(Gtk.Window ...)`."]
   :object ["inside an object"
            "Inside an object I expect properties like `:spacing 12`, child objects like `(Gtk.Label ...)`, relations like `(:top ...)`, and forms like `(on ...)`."]
   :relation ["inside a relation"
              "A relation like `(:top ...)` holds child objects such as `(Adw.HeaderBar)`."]
   :value ["as a value"
           "A value can be a string, a number, `true`, `false`, `nil`, a symbol, a vector, an object like `(Gtk.Label ...)`, `(_ \"text\")` or `(bind template.property)`."]
   :styles ["inside a `styles` form"
            "A `styles` form takes one vector of strings, like `(styles [\"suggested-action\" \"pill\"])`."]
   :setters ["inside a `setters` form"
             "Each value in a `setters` map is a string, a number, `true`, `false`, a symbol or `(_ \"text\")`."]
   :menu ["inside a `menu` form"
          "A menu holds sections like `(section ...)`, submenus like `(submenu ...)`, and items written as maps like `{:label \"Open\" :action \"app.open\"}`."]
   :menu-item ["as the key of a menu item"
               "An item is a map of attributes: keywords followed by values, like `{:label \"Open\" :action \"app.open\"}`."]
   :tag ["inside a `tag` form"
         "A `tag` holds attributes like `:object breakpoint_bin`, and content such as a string, a number, a symbol, `(_ \"text\")` or another `(tag ...)`."]
   :options ["among the options of a form"
             "Options are keyword/value pairs, like `:after true`."]})

(defmethod describe :unexpected-form
  [{:keys [span found where]}]
  (let [[where-phrase hint] (get where-phrases where
                                 ["here" "I do not know what to do with it."])]
    {:title "UNEXPECTED FORM"
     :parts [(str "I did not expect " (phrase found) " " where-phrase ":")
             [:excerpt span]
             hint]}))

(defmethod describe :invalid-list
  [{:keys [span problem found]}]
  {:title "INVALID LIST"
   :parts [(if (= problem :empty)
             "I found an empty list:"
             (str "I found a list that starts with " (phrase found) ":"))
           [:excerpt span]
           "A list has to start with a type name like `Gtk.Label`, a relation like `:top`, or a form like `on`."]})

(defmethod describe :missing-value
  [{:keys [span keyword]}]
  {:title "MISSING VALUE"
   :parts [(str "The keyword `:" keyword "` has no value after it:")
           [:excerpt span]
           (str "Every keyword needs exactly one value, like `:" keyword " 12`.")]})

(defmethod describe :wrong-value-type
  [{:keys [span what expected found]}]
  {:title "WRONG KIND OF VALUE"
   :parts [(str "`" what "` needs " (get expected-phrases expected "another kind of value")
                ", but I found " (phrase found) ":")
           [:excerpt span]]})

(defmethod describe :unknown-option
  [{:keys [span form option allowed suggestion]}]
  {:title "UNKNOWN OPTION"
   :parts (cond-> [(str "The `" form "` form has no option called `:" option "`:")
                   [:excerpt span]
                   (str "The options it understands are "
                        (join-and (map #(str "`:" % "`") allowed)) ".")]
            suggestion (conj (did-you-mean (str ":" suggestion))))})

(defmethod describe :invalid-tag-name
  [{:keys [span name]}]
  {:title "INVALID TAG NAME"
   :parts [(str "I do not recognize `" name "` as a tag name:")
           [:excerpt span]
           "A tag name is the name of the XML element, made of letters, digits, `-` and `_`, like `(tag condition ...)`."]})

(defmethod describe :duplicate-attribute
  [{:keys [span name first-span in]}]
  {:title "DUPLICATE ATTRIBUTE"
   :parts [(str "I found the attribute `:" name "` twice in the same " (or in "tag")
                ". The first one is here:")
           [:excerpt first-span]
           "and the second one is here:"
           [:excerpt span]]})

(defmethod describe :map-not-supported
  [{:keys [span]}]
  {:title "MAPS ARE NOT USED YET"
   :parts ["I found a map, but nothing in Rasma uses maps yet:"
           [:excerpt span]]})

(defmethod describe :duplicate-id
  [{:keys [span id first-span]}]
  {:title "DUPLICATE ID"
   :parts [(str "Two objects have the id `" id "`. The first one is here:")
           [:excerpt first-span]
           "and the second one is here:"
           [:excerpt span]
           "Ids must be unique within a file."]})

(defmethod describe :reserved-id
  [{:keys [span id]}]
  {:title "RESERVED ID"
   :parts [(str "`" id "` cannot be used as an id:")
           [:excerpt span]
           "In a binding, `template` means the template being defined, so no object can be called that. Please pick another id."]})

(defmethod describe :duplicate-property
  [{:keys [span name first-span from first-from]}]
  (letfn [(origin [form]
            (if form (str " (it comes from a `" form "` form)") ""))]
    {:title "DUPLICATE PROPERTY"
     :parts [(str "I found `:" name "` twice in the same object. The first one"
                  (origin first-from) " is here:")
             [:excerpt first-span]
             (str "and the second one" (origin from) " is here:")
             [:excerpt span]]}))

(defmethod describe :duplicate-option
  [{:keys [span form name first-span]}]
  {:title "DUPLICATE OPTION"
   :parts [(str "I found `" name "` twice in the same `" form "` form. The first one is here:")
           [:excerpt first-span]
           "and the second one is here:"
           [:excerpt span]]})

(defmethod describe :multiple-templates
  [{:keys [span first-span]}]
  {:title "MORE THAN ONE TEMPLATE"
   :parts ["I found a second template in this file:"
           [:excerpt span]
           "The first one is here:"
           [:excerpt first-span]
           "GTK loads a template by its type, so a file should hold only one. Put each template in its own file."]})

(defmethod describe :unknown-id
  [{:keys [span name suggestion]}]
  (if (= name "template")
    {:title "NO TEMPLATE HERE"
     :parts ["I found `template`, but this file has no template:"
             [:excerpt span]
             "`template` refers to the template being defined, so it can only be used inside a `(template ...)`."]}
    {:title "UNKNOWN ID"
     :parts (cond-> [(str "I cannot find an object with the id `" name "`:")
                     [:excerpt span]
                     (str "An object gets an id with `:id`, like `:id " name "`.")]
              suggestion (conj (did-you-mean suggestion)))}))

(defmethod describe :invalid-type-name
  [{:keys [span name where suggestion]}]
  (cond
    (= where :template-name)
    {:title "INVALID TEMPLATE NAME"
     :parts [(str "I do not recognize the template name `" name "`:")
             [:excerpt span]
             "A template for your own widget is named plainly, like `(template MyWindow ...)`. A template for a library type uses its full name, like `(template Gtk.ListItem ...)`."]}

    :else
    {:title "UNKNOWN TYPE NAME"
     :parts (cond-> [(str "I do not recognize the type name `" name "`:")
                     [:excerpt span]
                     (str "A type from a library is written `Namespace.Class`, like `Gtk.Box`. "
                          "Your own widget is written `app/Name`, like `app/" name "`.")]
              suggestion (conj (did-you-mean suggestion)))}))

(defmethod describe :missing-using
  [{:keys [span library usage]}]
  {:title "MISSING USING FORM"
   :parts [(str "This file uses " library ", but it never says which version:")
           [:excerpt span]
           (str "Add `" usage "` near the top of the file.")]})

(defmethod describe :default
  [{:keys [kind span]}]
  {:title "ERROR"
   :parts (cond-> [(str "Something went wrong: " (name kind) ".")]
            span (conj [:excerpt span]))})

(defn render-error
  "Renders error data as text. `source` is the text that was being read.
  Options: :file, a name to show in the header."
  ([data source]
   (render-error data source nil))
  ([data source {:keys [file]}]
   (let [lines (source-lines source)
         {:keys [title parts]} (describe data)
         body (map (fn [part]
                     (if (string? part)
                       part
                       (excerpt lines (second part))))
                   parts)]
     (string/join "\n\n" (cons (header title file) body)))))

(defn render-errors
  "Renders several errors, one after the other. Options:
    :file  a name to show in each header
    :max   show at most this many errors (nil shows all)
    :more  extra text for the line that says how many were not shown"
  [errors source {:keys [file max more]}]
  (let [shown (if max (take max errors) errors)
        hidden (- (count errors) (count shown))
        rendered (map #(render-error % source {:file file}) shown)
        footer (when (pos? hidden)
                 [(str "... and " (plural hidden "more error") " not shown."
                       (when more (str " " more)))])]
    (string/join "\n\n" (concat rendered footer))))
