(ns rasma.render-test
  (:require [clojure.string :as string]
            [clojure.test :refer [deftest is]]
            [rasma.compiler :as compiler]
            [rasma.errors :as errors]
            [rasma.reader :as reader]
            [rasma.render :as render]))

(defn- render-source
  "Reads `source`, and renders the error it throws. Returns nil if there is
  no error."
  [source]
  (try
    (reader/read-all source)
    nil
    (catch clojure.lang.ExceptionInfo e
      (render/render-error (errors/error-data e) source {:file "window.rsm"}))))

;; Exact output

(deftest rendering-an-unclosed-string
  (is (= (string/join
          "\n"
          ["-- UNCLOSED STRING -------------------------------------------------- window.rsm"
          ""
          "I found the start of a string, but I never found the end:"
          ""
          "2|   :label \"Hello"
          "            ^^^^^^"
          ""
          "A string must end with a `\"` on the same line. To put a line break inside a string, write `\\n`."])
         (render-source "(Gtk.Label\n  :label \"Hello\n  :xalign 0)"))))

(deftest rendering-a-mismatched-bracket-shows-both-places
  (is (= (string/join
          "\n"
          ["-- MISMATCHED BRACKET ----------------------------------------------- window.rsm"
          ""
          "I was reading a list that starts here:"
          ""
          "1| (Gtk.Box"
          "   ^"
          ""
          "I expected it to end with `)`, but I found `]`:"
          ""
          "2|   :spacing 12]"
          "                ^"
          ""
          "A `(` must be closed by `)`."])
         (render-source "(Gtk.Box\n  :spacing 12]"))))

(deftest rendering-a-multi-line-span-underlines-the-first-line
  (is (= (string/join
          "\n"
          ["-- INCOMPLETE MAP --------------------------------------------------- window.rsm"
          ""
          "A map needs a value for every key, but this map has 3 forms:"
          ""
          "1| {:a 1"
          "   ^^^^^"
          ""
          "Keys and values come in pairs, like `{:a 1 :b 2}`. Is a value missing, or is there an extra key?"])
         (render-source "{:a 1\n :b}"))))

(deftest rendering-keeps-tabs-in-the-caret-padding
  (is (= (string/join
          "\n"
          ["-- INVALID KEYWORD -------------------------------------------------- window.rsm"
          ""
          "I found a keyword that starts with two colons:"
          ""
          "2| \t::b)"
          "   \t^^^"
          ""
          "A keyword has a single colon, like `:title`."])
         (render-source "(a\n\t::b)"))))

(deftest rendering-counts-an-emoji-as-one-column
  (is (= (string/join
          "\n"
          ["-- INVALID KEYWORD -------------------------------------------------- window.rsm"
          ""
          "I found a keyword that starts with two colons:"
          ""
          "1| (a \ud83d\ude00 ::b)"
          "        ^^^"
          ""
          "A keyword has a single colon, like `:title`."])
         (render-source "(a \ud83d\ude00 ::b)"))))

;; Structure

(deftest header-is-as-wide-as-the-terminal
  (let [header (first (string/split-lines (render-source "(a ::b)")))]
    (is (= 80 (count header)))
    (is (string/starts-with? header "-- INVALID KEYWORD -"))
    (is (string/ends-with? header " window.rsm"))))

(deftest header-without-a-file-name
  (let [data (try (reader/read-all "(a ::b)")
                  (catch clojure.lang.ExceptionInfo e (errors/error-data e)))
        header (first (string/split-lines
                       (render/render-error data "(a ::b)")))]
    (is (= 80 (count header)))
    (is (not (string/includes? header "window.rsm")))))

;; Every kind of error the reader can produce has its own message

(deftest every-reader-error-is-rendered
  (doseq [source [":"
                  "::a"
                  ":2a"
                  ":a.b"
                  "99999999999999999999"
                  "1e999"
                  "1e-999"
                  "\"abc"
                  "\"a\\qb\""
                  "(a"
                  "[a"
                  "{:a"
                  ")"
                  "(a]"
                  "{:a}"
                  "#_a"
                  "\\a"
                  "^a"]]
    (let [text (render-source source)]
      (is (string? text) source)
      (is (string/starts-with? text "-- ") source)
      (is (not (string/includes? text "Something went wrong")) source)
      (is (string/includes? text "1| ") source))))

(deftest unknown-kinds-still-render
  (let [text (render/render-error {:kind :something-new :span nil} "")]
    (is (string/includes? text "-- ERROR "))
    (is (string/includes? text "something-new"))))

(deftest error-data-only-recognizes-rasma-errors
  (is (nil? (errors/error-data (ex-info "other" {:foo 1}))))
  (is (nil? (errors/error-data (Exception. "plain"))))
  (is (= :a (:kind (errors/error-data (errors/error :a nil {}))))))

;; Line breaks

(deftest rendering-with-every-kind-of-line-break
  (doseq [[label source] [["LF" "(a\n  ::b)"]
                          ["CRLF" "(a\r\n  ::b)"]
                          ["CR" "(a\r  ::b)"]]]
    (let [lines (string/split-lines (render-source source))
          excerpt (first (filter #(string/starts-with? % "2| ") lines))]
      (is (= "2|   ::b)" excerpt) label))))

;; Tab alignment: simulate a terminal with a tab stop every 8 columns

(defn- visual-column
  "The column a terminal would draw character number `index` of `line` at."
  [line index]
  (reduce (fn [column character]
            (if (= character \tab)
              (* 8 (inc (quot column 8)))
              (inc column)))
          0
          (take index line)))

(deftest carets-line-up-with-the-source-when-tabs-are-expanded
  (doseq [[label source] [["tab first" "\t::b"]
                          ["two tabs" "\t\t::b"]
                          ["text then tab" "(a\t::b)"]
                          ["spaces then tab" "  \t::b"]
                          ["tab after a wide gutter"
                           (str (apply str (repeat 9 "\n")) "\t::b")]]]
    (let [lines (string/split-lines (render-source source))
          source-index (first (keep-indexed
                               (fn [i line]
                                 (when (re-find #"^\d+\| " line) i))
                               lines))
          source-line (nth lines source-index)
          caret-line (nth lines (inc source-index))]
      (is (= (visual-column source-line (string/index-of source-line "::"))
             (visual-column caret-line (string/index-of caret-line "^")))
          label))))

;; The error contract

(deftest the-arguments-of-error-win-over-the-data
  (let [data (errors/error-data
              (errors/error :real-kind nil {:kind :wrong :span :wrong :x 1}))]
    (is (= :real-kind (:kind data)))
    (is (nil? (:span data)))
    (is (= 1 (:x data)))))
;; --- Analyzer errors -------------------------------------------------------

(defn- with-gtk
  "Adds the `(using Gtk 4.0)` every file needs after the source, so that it
  does not change any line or column."
  [source]
  (if (string/includes? source "(using Gtk")
    source
    (str source "\n(using Gtk 4.0)")))

(defn- render-first-error
  [source]
  (let [result (compiler/compile-source source)]
    (render/render-error (first (:errors result)) source {:file "window.rsm"})))

(defn- render-analyzed
  "Compiles `source` (with `using Gtk` added) and renders the first error."
  [source]
  (render-first-error (with-gtk source)))

(deftest rendering-a-duplicate-id-shows-both-places
  (is (= (string/join
          "\n"
          ["-- DUPLICATE ID ----------------------------------------------------- window.rsm"
          ""
          "Two objects have the id `title`. The first one is here:"
          ""
          "2|   (Gtk.Label :id title)"
          "                    ^^^^^"
          ""
          "and the second one is here:"
          ""
          "3|   (Gtk.Label :id title))"
          "                    ^^^^^"
          ""
          "Ids must be unique within a file."])
         (render-analyzed "(Gtk.Box\n  (Gtk.Label :id title)\n  (Gtk.Label :id title))"))))

(deftest rendering-an-unknown-type-name
  (is (= (string/join
          "\n"
          ["-- UNKNOWN TYPE NAME ------------------------------------------------ window.rsm"
          ""
          "I do not recognize the type name `Label`:"
          ""
          "2|   (Label :label \"Hi\"))"
          "      ^^^^^"
          ""
          "A type from a library is written `Namespace.Class`, like `Gtk.Box`. Your own widget is written `app/Name`, like `app/Label`."])
         (render-analyzed "(Gtk.Box\n  (Label :label \"Hi\"))"))))

(deftest rendering-an-unknown-option-lists-the-allowed-ones
  (is (= (string/join
          "\n"
          ["-- UNKNOWN OPTION --------------------------------------------------- window.rsm"
          ""
          "The `on` form has no option called `:afte`:"
          ""
          "2|   (on clicked f :afte true))"
          "                   ^^^^^"
          ""
          "The options it understands are `:after`, `:object` and `:swapped`."
          ""
          "Did you mean `:after`?"])
         (render-analyzed "(Gtk.Button\n  (on clicked f :afte true))"))))

(deftest rendering-a-missing-value
  (is (= (string/join
          "\n"
          ["-- MISSING VALUE ---------------------------------------------------- window.rsm"
          ""
          "The keyword `:spacing` has no value after it:"
          ""
          "2|   :spacing)"
          "     ^^^^^^^^"
          ""
          "Every keyword needs exactly one value, like `:spacing 12`."])
         (render-analyzed "(Gtk.Box\n  :spacing)"))))

(deftest rendering-a-missing-using-form
  (is (= (string/join
          "\n"
          ["-- MISSING USING FORM ----------------------------------------------- window.rsm"
          ""
          "This file uses Gtk, but it never says which version:"
          ""
          "1| (Gtk.Window"
          "   ^^^^^^^^^^^"
          ""
          "Add `(using Gtk 4.0)` near the top of the file."])
         (render-first-error "(Gtk.Window\n  :title \"Hello\")"))))

(deftest rendering-a-property-that-clashes-with-margins
  (is (= (string/join
          "\n"
          ["-- DUPLICATE PROPERTY ----------------------------------------------- window.rsm"
          ""
          "I found `:margin-top` twice in the same object. The first one is here:"
          ""
          "2|   :margin-top 4"
          "     ^^^^^^^^^^^"
          ""
          "and the second one (it comes from a `margins` form) is here:"
          ""
          "3|   (margins :all 12))"
          "              ^^^^"])
         (render-analyzed "(Gtk.Box\n  :margin-top 4\n  (margins :all 12))"))))

(deftest rendering-an-unknown-setter-target
  (is (= (string/join
          "\n"
          ["-- UNKNOWN ID ------------------------------------------------------- window.rsm"
          ""
          "I cannot find an object with the id `bax`:"
          ""
          "3|   (setters {bax.orientation vertical}))"
          "               ^^^^^^^^^^^^^^^"
          ""
          "An object gets an id with `:id`, like `:id bax`."
          ""
          "Did you mean `box`?"])
         (render-analyzed "(Gtk.Box :id box)\n(Adw.Breakpoint\n  (setters {bax.orientation vertical}))"))))

(deftest rendering-a-duplicate-menu-attribute
  (is (= (string/join
          "\n"
          ["-- DUPLICATE ATTRIBUTE ---------------------------------------------- window.rsm"
          ""
          "I found the attribute `:label` twice in the same menu item. The first one is here:"
          ""
          "3|     {:label \"About\""
          "        ^^^^^^"
          ""
          "and the second one is here:"
          ""
          "4|      :label \"Info\"}))"
          "        ^^^^^^"])
         (render-analyzed "(menu primary-menu\n  (section\n    {:label \"About\"\n     :label \"Info\"}))"))))

(deftest every-analyzer-error-is-rendered
  (doseq [source ["(Gtk.Box :b)"
                  "(using Gtk)"
                  "(using Gtk 4.0)\n(Gtk.Box (using Adw 1))"
                  "42"
                  "()"
                  "(Gtk.Box :id \"x\")"
                  "(Gtk.Button (on clicked f :afte true))"
                  "(Gtk.Box :b {:c 1})"
                  "(Gtk.Box (:top 1))"
                  "(Gtk.Box :b [:c])"
                  "(Gtk.Box :b (_ 1))"
                  "(Gtk.Box (Gtk.Label :id a) (Gtk.Label :id a))"
                  "(Gtk.Box :b 1 :b 2)"
                  "(Gtk.Label :id template)"
                  "(template A :extends Gtk.Box)\n(template B :extends Gtk.Box)"
                  "(Gtk.Label :label (bind nobody.x))"
                  "(Gtk.Box (tag))"
                  "(Gtk.Box (tag a/b))"
                  "(Gtk.Box (tag x :a 1 :a 2))"
                  "(Gtk.Box (tag x :a [1]))"
                  "(Gtk.Box (tag x [a]))"
                  "(Gtk.Label :label (bind template.x))"
                  "(Box)"
                  "(type A)"
                  "(callback f)"
                  "(template app/X)"
                  "(template T :extends Window)"
                  "(Gtk.Box (margins))"
                  "(Gtk.Box (margins :tp 1))"
                  "(Gtk.Box (margins :all \"x\"))"
                  "(Gtk.Box (margins :all 1 :all 2))"
                  "(Gtk.Box :margin-top 1 (margins :all 2))"
                  "(Gtk.Box (margins :top 1) (margins :all 2))"
                  "(Gtk.Box (styles))"
                  "(Gtk.Box (styles [a]))"
                  "(Gtk.Box (setters))"
                  "(Gtk.Box (setters {a.b [x]}))"
                  "(Gtk.Box (setters {a.b 1 a.b 2}))"
                  "(Gtk.Box (setters {a.b 1}))"
                  "(margins :all 1)"
                  "(menu)"
                  "(menu m :a 1)"
                  "(menu m \"x\")"
                  "(menu m (section {}))"
                  "(menu m {\"a\" 1})"
                  "(menu m {:a [x]})"
                  "(menu m {:a 1 :a 2})"
                  "(menu m (section :a))"
                  "(menu m (section :a 1 :a 2))"
                  "(Gtk.Box (menu m))"]]
    (let [source (with-gtk source)
          result (compiler/compile-source source)
          text (render/render-error (first (:errors result)) source)]
      (is (seq (:errors result)) source)
      (is (string/starts-with? text "-- ") source)
      (is (not (string/includes? text "Something went wrong")) source))))

(deftest a-file-without-using-gtk-is-rendered
  (let [text (render-first-error "(Gtk.Window)")]
    (is (string/starts-with? text "-- MISSING USING FORM"))))

(deftest every-type-name-problem-has-its-own-explanation
  (doseq [[source title] [["(Box)" "UNKNOWN TYPE NAME"]
                          ["(type A)" "UNKNOWN TYPE NAME"]
                          ["(callback f)" "UNKNOWN TYPE NAME"]
                          ["(template app/X)" "INVALID TEMPLATE NAME"]
                          ["(template T :extends Window)" "UNKNOWN TYPE NAME"]]]
    (is (string/includes? (render-analyzed source) (str "-- " title " -")) source)))

(deftest every-kind-of-unexpected-form-has-a-hint
  (doseq [source ["42" "(Gtk.Box 1)" "(Gtk.Box (:top 1))" "(Gtk.Box (tag x [a]))"
                  "(Gtk.Box (styles [a]))" "(Gtk.Box (setters {a.b [x]}))"
                  "(Gtk.Box (margins 12))"
                  "(menu m \"x\")" "(menu m {\"a\" 1})"
                  "(Gtk.Box :b [:c])" "(Gtk.Box (on clicked f 1))"]]
    (let [text (render-analyzed source)]
      (is (string/includes? text "UNEXPECTED FORM") source)
      (is (not (string/includes? text "I do not know what to do with it"))
          source))))

(deftest rendering-several-errors
  (let [source (with-gtk "(Gtk.Box :b)\n(Gtk.Box :d)\n(Gtk.Box :f)")
        errors (:errors (compiler/compile-source source))
        all (render/render-errors errors source {:file "x.rsm"})
        capped (render/render-errors errors source
                                     {:file "x.rsm" :max 2 :more "Use --max-errors."})]
    (is (= 3 (count (re-seq #"-- MISSING VALUE" all))))
    (is (not (string/includes? all "not shown")))
    (is (= 2 (count (re-seq #"-- MISSING VALUE" capped))))
    (is (string/ends-with? capped "... and 1 more error not shown. Use --max-errors."))))
