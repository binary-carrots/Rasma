(ns rasma.suggest-test
  (:require [clojure.test :refer [deftest is]]
            [rasma.suggest :as suggest]))

(deftest finds-a-likely-typo
  (is (= "save_file" (suggest/closest "save_fiel" ["save_file" "quit"])))
  (is (= "layout" (suggest/closest "layuot" ["sidebar" "layout"])))
  (is (= "after" (suggest/closest "afte" ["after" "swapped" "object"]))))

(deftest picks-the-nearest-candidate
  (is (= "title" (suggest/closest "titel" ["tile" "title" "subtitle"]))))

(deftest suggests-nothing-when-nothing-is-close
  (is (nil? (suggest/closest "zzz" ["save_file" "quit"])))
  (is (nil? (suggest/closest "x" ["y"])))
  (is (nil? (suggest/closest "anything" []))))

(deftest never-suggests-the-same-name
  (is (nil? (suggest/closest "save_file" ["save_file"]))))
