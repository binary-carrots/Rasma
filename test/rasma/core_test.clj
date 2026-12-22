(ns rasma.core-test
  (:require [clojure.string :as string]
            [clojure.test :refer [deftest is]]
            [rasma.core :as core]))

(defn- temp-file
  "Writes `content` to a temporary .rsm file and returns its path."
  [content]
  (let [file (java.io.File/createTempFile "rasma-test" ".rsm")]
    (.deleteOnExit file)
    (spit file content)
    (.getPath file)))

(deftest reading-a-valid-file
  (let [path (temp-file "(using Gtk 4.0)\n(using Adw 1)")
        result (core/run [path])]
    (is (= 0 (:exit result)))
    (is (= (str "OK: " path " (2 top-level forms)") (:out result)))
    (is (= "" (:err result)))))

(deftest one-form-is-singular
  (let [path (temp-file "(using Gtk 4.0)")]
    (is (= (str "OK: " path " (1 top-level form)")
           (:out (core/run [path]))))))

(deftest printing-the-syntax-tree
  (let [path (temp-file "(using Gtk 4.0)\n(Gtk.Label :label \"c\" :xalign 1)")
        result (core/run ["--ast" path])]
    (is (= 0 (:exit result)))
    (is (= (string/join "\n"
                        ["list [1:1-1:16]"
                         "  symbol using [1:2-1:7]"
                         "  symbol Gtk [1:8-1:11]"
                         "  float 4.0 [1:12-1:15]"
                         "list [2:1-2:33]"
                         "  symbol Gtk.Label [2:2-2:11]"
                         "  keyword :label [2:12-2:18]"
                         "  string \"c\" [2:19-2:22]"
                         "  keyword :xalign [2:23-2:30]"
                         "  integer 1 [2:31-2:32]"])
           (:out result)))))

(deftest the-tree-is-printed-even-when-the-analyzer-complains
  (let [result (core/run ["--ast" (temp-file "(using Gtk 4.0)\n(Gtk.Box :b)")])]
    (is (= 1 (:exit result)))
    (is (string/starts-with? (:out result) "list [1:1-1:16]"))
    (is (string/starts-with? (:err result) "-- MISSING VALUE"))))

(deftest printing-the-model
  (let [result (core/run ["--model" (temp-file "(using Gtk 4.0)\n(Gtk.Label :label \"Hi\")")])]
    (is (= 0 (:exit result)))
    (is (string/includes? (:out result) ":type \"Gtk.Label\""))
    (is (string/includes? (:out result) ":name \"label\""))
    (is (not (string/includes? (:out result) ":span")))))

(deftest printing-every-kind-of-atom
  (let [out (:out (core/run ["--ast" (temp-file "(nil true 1.5 [] {})")]))]
    (is (string/includes? out "nil nil "))
    (is (string/includes? out "boolean true "))
    (is (string/includes? out "float 1.5 "))
    (is (string/includes? out "vector [1:"))
    (is (string/includes? out "map [1:"))))

(deftest the-option-can-come-after-the-file
  (let [path (temp-file "(a)")]
    (is (= (:out (core/run ["--ast" path]))
           (:out (core/run [path "--ast"]))))))

(deftest reporting-a-malformed-file
  (let [path (temp-file "(Gtk.Label :label \"Hi)")
        result (core/run [path])]
    (is (= 1 (:exit result)))
    (is (= "" (:out result)))
    (is (string/starts-with? (:err result) "-- UNCLOSED STRING"))
    (is (string/includes? (:err result) path))))

(deftest reading-a-file-that-does-not-exist
  (let [result (core/run ["/no/such/file.rsm"])]
    (is (= 2 (:exit result)))
    (is (string/starts-with? (:err result)
                             "Could not read /no/such/file.rsm"))))

(deftest usage-errors
  (doseq [args [[] ["a.rsm" "b.rsm"] ["--nope" "a.rsm"]]]
    (let [result (core/run args)]
      (is (= 2 (:exit result)) (pr-str args))
      (is (string/includes? (:err result) "Usage: rasma") (pr-str args))))
  (is (string/includes? (:err (core/run ["--nope" "a.rsm"]))
                        "Unknown option: --nope")))

(deftest asking-for-help
  (let [result (core/run ["--help"])]
    (is (= 0 (:exit result)))
    (is (string/includes? (:out result) "Usage: rasma"))
    (is (= "" (:err result))))
  (is (= 0 (:exit (core/run ["-h"])))))

(def ^:private four-errors
  "(using Gtk 4.0)\n(Gtk.Box :b)\n(Gtk.Box :d)\n(Gtk.Box :f)\n(Gtk.Box :h)")

(deftest errors-are-capped-by-default
  (let [err (:err (core/run [(temp-file four-errors)]))]
    (is (= 3 (count (re-seq #"-- MISSING VALUE" err))))
    (is (string/includes? err "... and 1 more error not shown."))
    (is (string/includes? err "--max-errors"))))

(deftest the-cap-can-be-changed
  (let [path (temp-file four-errors)
        all (:err (core/run ["--max-errors" "10" path]))
        one (:err (core/run [path "--max-errors" "1"]))]
    (is (= 4 (count (re-seq #"-- MISSING VALUE" all))))
    (is (not (string/includes? all "not shown")))
    (is (= 1 (count (re-seq #"-- MISSING VALUE" one))))
    (is (string/includes? one "... and 3 more errors not shown."))))

(deftest a-bad-cap-is-a-usage-error
  (doseq [args [["--max-errors" "0" "a.rsm"]
                ["--max-errors" "many" "a.rsm"]
                ["a.rsm" "--max-errors"]]]
    (let [result (core/run args)]
      (is (= 2 (:exit result)) (pr-str args))
      (is (string/includes? (:err result) "--max-errors needs a positive number")
          (pr-str args)))))

(deftest a-file-with-a-menu
  (let [path (temp-file "(using Gtk 4.0)\n(menu m (section {:label (_ \"Open\") :action \"app.open\"}))")
        result (core/run ["--model" path])]
    (is (= 0 (:exit result)))
    (is (string/includes? (:out result) ":menus"))
    (is (string/includes? (:out result) ":name \"action\""))
    (is (not (string/includes? (:out result) ":span")))))

(deftest a-broken-menu-is-reported
  (let [result (core/run [(temp-file "(using Gtk 4.0)\n(menu m (section {:label}))")])]
    (is (= 1 (:exit result)))))
