(ns rasma.options
  "Reading `:keyword value` options from the arguments of a form. Shared by
  the analyzer and by the shorthand forms, so that every form reports option
  problems in the same way."
  (:require [rasma.suggest :as suggest]))

(defn- kind?
  [node kind]
  (= kind (:kind node)))

(defn parse
  "Reads keyword/value pairs from `items`, a sequence of nodes.

  `report` is a function called as (report kind span data) for each problem.
  `spec` maps each allowed option to the kind its value must have.

  Returns a map of option -> value node, or nil if anything was wrong (the
  problems are already reported). Each value node also carries the node of
  its keyword under :option-key, so that callers can point at it."
  [report form-name items spec]
  (loop [items items
         options {}
         seen {}
         ok? true]
    (if (empty? items)
      (when ok? options)
      (let [key-node (first items)
            value-node (second items)]
        (if-not (kind? key-node :keyword)
          (do (report :unexpected-form (:span key-node)
                      {:found (:kind key-node) :where :options :form form-name})
              (recur (rest items) options seen false))
          (let [option (:value key-node)
                allowed (map name (keys spec))]
            (cond
              (not (contains? spec option))
              (do (report :unknown-option (:span key-node)
                          {:form form-name
                           :option (name option)
                           :allowed (vec (sort allowed))
                           :suggestion (suggest/closest (name option) allowed)})
                  (recur (if (and value-node (not (kind? value-node :keyword)))
                           (nnext items)
                           (rest items))
                         options seen false))

              (or (nil? value-node) (kind? value-node :keyword))
              (do (report :missing-value (:span key-node) {:keyword (name option)})
                  (recur (rest items) options seen false))

              (not= (spec option) (:kind value-node))
              (do (report :wrong-value-type (:span value-node)
                          {:what (str ":" (name option))
                           :expected (spec option)
                           :found (:kind value-node)})
                  (recur (nnext items) options seen false))

              (contains? seen option)
              (do (report :duplicate-option (:span key-node)
                          {:form form-name
                           :name (str ":" (name option))
                           :first-span (get seen option)})
                  (recur (nnext items) options seen false))

              :else
              (recur (nnext items)
                     (assoc options option (assoc value-node :option-key key-node))
                     (assoc seen option (:span key-node))
                     ok?))))))))
