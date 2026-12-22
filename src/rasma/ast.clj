(ns rasma.ast
  (:require [clojure.string :as string]))

(defrecord Span
           [start-offset
            end-offset
            start-line
            start-column
            end-line
            end-column])

(defrecord Node
           [kind
            value
            span])

(defn make-span
  [start-offset end-offset
   start-line start-column
   end-line end-column]
  (->Span start-offset
          end-offset
          start-line start-column
          end-line end-column))

(defn make-node
  [kind value span]
  (->Node kind value span))

(def collection-kinds
  #{:list :vector :map})

(defn- span-label
  [span]
  (str "[" (:start-line span) ":" (:start-column span)
       "-" (:end-line span) ":" (:end-column span) "]"))

(defn- value-label
  [{:keys [kind value]}]
  (cond
    (= kind :string) (pr-str value)
    (nil? value) "nil"
    :else (str value)))

(defn format-tree
  "Returns `node` and its children as indented text, one node per line,
  with the source span of each. Meant for debugging."
  ([node]
   (format-tree node 0))
  ([node depth]
   (let [indent (apply str (repeat (* 2 depth) " "))
         kind (:kind node)]
     (if (contains? collection-kinds kind)
       (string/join "\n"
                    (cons (str indent (name kind) " " (span-label (:span node)))
                          (map #(format-tree % (inc depth)) (:value node))))
       (str indent (name kind) " " (value-label node) " "
            (span-label (:span node)))))))
