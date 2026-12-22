(ns rasma.compiler
  "The compilation pipeline, as a library. Nothing in here prints, reads
  files or exits the process, so it can be called from the command line,
  from a macro, or from tests."
  (:require [rasma.analyzer :as analyzer]
            [rasma.errors :as errors]
            [rasma.reader :as reader]))

(defn- read-stage
  [context]
  (assoc context :forms (reader/read-all (:source context))))

(defn- analyze-stage
  [context]
  (merge context (analyzer/analyze (:forms context) (:source context))))

;; Each stage takes the context map and returns it with more keys added. A
;; stage that finds problems adds an :errors vector, and the pipeline stops.
;; The emitter will be added to this vector.
(def ^:private stages
  [read-stage
   analyze-stage])

(defn- run-stage
  [context stage]
  (let [result (stage context)]
    (if (seq (:errors result))
      (reduced result)
      result)))

(defn compile-source
  "Runs `source` through the pipeline.

  Returns a map of results, currently {:forms [...] :model {...}}. If the
  source has problems it returns {:errors [...]} instead, with :forms too
  when the source could at least be read. Anything that is not a Rasma
  error is a bug and is thrown."
  [source]
  (try
    (dissoc (reduce run-stage {:source source} stages) :source)
    (catch clojure.lang.ExceptionInfo exception
      (if-let [data (errors/error-data exception)]
        {:errors [data]}
        (throw exception)))))
