(ns rasma.test-runner
  (:require [clojure.test :as test]
            [rasma.analyzer-test]
            [rasma.compiler-test]
            [rasma.core-test]
            [rasma.reader-test]
            [rasma.render-test]
            [rasma.suggest-test]))

(defn -main
  [& _args]
  (let [result (test/run-tests 'rasma.reader-test
                               'rasma.analyzer-test
                               'rasma.suggest-test
                               'rasma.render-test
                               'rasma.compiler-test
                               'rasma.core-test)]
    (when (pos? (+ (:fail result) (:error result)))
      (System/exit 1))))
