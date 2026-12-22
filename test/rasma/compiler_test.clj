(ns rasma.compiler-test
  (:require [clojure.test :refer [deftest is]]
            [rasma.compiler :as compiler]
            [rasma.reader :as reader]))

(deftest compiling-valid-source
  (let [result (compiler/compile-source "(using Gtk 4.0)\n(using Adw 1)")]
    (is (= #{:forms :model} (set (keys result))))
    (is (= 2 (count (:forms result))))
    (is (= :list (:kind (first (:forms result)))))
    (is (= 2 (count (:usings (:model result)))))))

(deftest compiling-nothing
  (doseq [source ["" "; just a comment"]]
    (let [result (compiler/compile-source source)]
      (is (= [] (:forms result)))
      (is (= [] (:usings (:model result)))))))

(deftest reader-errors-stop-the-pipeline
  (let [result (compiler/compile-source "(a b")]
    (is (= [:errors] (keys result)))
    (is (= 1 (count (:errors result))))
    (is (= :unclosed-collection (:kind (first (:errors result)))))
    (is (= 1 (:start-column (:span (first (:errors result))))))))

(deftest analyzer-errors-are-all-returned-with-the-forms
  (let [result (compiler/compile-source
                "(using Gtk 4.0)\n(Gtk.Box :b)\n(Gtk.Box :d)")]
    (is (= #{:forms :errors} (set (keys result))))
    (is (= [:missing-value :missing-value] (mapv :kind (:errors result))))
    (is (= 3 (count (:forms result))))))

(deftest bugs-are-not-swallowed
  (with-redefs [reader/read-all (fn [_] (throw (ex-info "a bug" {:foo 1})))]
    (is (thrown-with-msg? clojure.lang.ExceptionInfo #"a bug"
                          (compiler/compile-source "(a)")))))
