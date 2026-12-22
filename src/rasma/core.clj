(ns rasma.core
  "The command line interface. This is the only namespace that reads files,
  prints or exits."
  (:require [clojure.pprint :as pprint]
            [clojure.string :as string]
            [rasma.analyzer :as analyzer]
            [rasma.ast :as ast]
            [rasma.compiler :as compiler]
            [rasma.render :as render]))

(def ^:private default-max-errors 3)

(def ^:private usage
  (string/join "\n"
               ["Usage: rasma [options] <file.rsm>"
                ""
                "Options:"
                "  --ast             Print the syntax tree"
                "  --model           Print the model the analyzer builds"
                "  --max-errors N    Show at most N errors (default 3)"
                "  -h, --help        Show this help"]))

(defn- parse-args
  [args]
  (loop [args args
         options {}
         files []]
    (if (empty? args)
      {:options options :files files}
      (let [arg (first args)]
        (cond
          (contains? #{"-h" "--help"} arg)
          (recur (rest args) (assoc options :help true) files)

          (= arg "--ast")
          (recur (rest args) (assoc options :ast true) files)

          (= arg "--model")
          (recur (rest args) (assoc options :model true) files)

          (= arg "--max-errors")
          (let [value (parse-long (or (second args) ""))]
            (if (and value (pos? value))
              (recur (nnext args) (assoc options :max-errors value) files)
              {:error "--max-errors needs a positive number"}))

          (string/starts-with? arg "-")
          {:error (str "Unknown option: " arg)}

          :else
          (recur (rest args) options (conj files arg)))))))

(defn- read-file
  "Returns {:source text} or {:io-error message}."
  [path]
  (try
    {:source (slurp path)}
    (catch java.io.IOException exception
      {:io-error (str "Could not read " path ": " (ex-message exception))})))

(defn- plural
  [number noun]
  (str number " " noun (when (not= 1 number) "s")))

(defn- output
  "What goes to standard output: the trees that were asked for, or a
  one-line summary when the source is fine and nothing was asked for."
  [result path options]
  (let [parts (cond-> []
                (and (:ast options) (:forms result))
                (conj (string/join "\n" (map ast/format-tree (:forms result))))

                (and (:model options) (:model result))
                (conj (string/trim-newline
                       (with-out-str
                         (pprint/pprint (analyzer/strip-spans (:model result)))))))]
    (cond
      (seq parts) (string/join "\n\n" parts)
      (:errors result) ""
      :else (str "OK: " path " ("
                 (plural (count (:forms result)) "top-level form") ")"))))

(defn- run-file
  [path options]
  (let [{:keys [source io-error]} (read-file path)]
    (if io-error
      {:exit 2 :out "" :err io-error}
      (let [result (compiler/compile-source source)
            errors (:errors result)]
        {:exit (if (seq errors) 1 0)
         :out (output result path options)
         :err (if (seq errors)
                (render/render-errors
                 errors source
                 {:file path
                  :max (:max-errors options default-max-errors)
                  :more "Fix the ones above first, or use --max-errors to see more."})
                "")}))))

(defn run
  "Runs the command line interface and returns {:exit code :out text :err text}.
  It does not print or exit, so it can be tested."
  [args]
  (let [{:keys [options files error]} (parse-args args)]
    (cond
      error
      {:exit 2 :out "" :err (str error "\n\n" usage)}

      (:help options)
      {:exit 0 :out usage :err ""}

      (not= 1 (count files))
      {:exit 2 :out "" :err (str "Expected exactly one input file.\n\n" usage)}

      :else
      (run-file (first files) options))))

(defn -main
  [& args]
  (let [{:keys [exit out err]} (run args)]
    (when (seq out)
      (println out))
    (when (seq err)
      (binding [*out* *err*]
        (println err)))
    (System/exit exit)))
