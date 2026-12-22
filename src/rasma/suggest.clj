(ns rasma.suggest
  "Finding the name someone probably meant, for \"Did you mean ...?\"")

(defn- distance
  "The edit distance between strings `a` and `b`: the number of insertions,
  deletions, substitutions and swaps of two neighbouring characters needed
  to turn one into the other. Counting a swap as one edit matters, because
  swapped letters are the most common typo."
  [a b]
  (let [a (vec a)
        b (vec b)]
    (loop [i 1
           before-previous nil
           previous (vec (range (inc (count b))))]
      (if (> i (count a))
        (peek previous)
        (recur
         (inc i)
         previous
         (reduce
          (fn [row j]
            (let [cost (if (= (a (dec i)) (b (dec j))) 0 1)
                  best (min (inc (peek row))
                            (inc (previous j))
                            (+ (previous (dec j)) cost))
                  swapped? (and (> i 1) (> j 1)
                                (= (a (dec i)) (b (- j 2)))
                                (= (a (- i 2)) (b (dec j))))]
              (conj row (if swapped?
                          (min best (inc (before-previous (- j 2))))
                          best))))
          [i]
          (range 1 (inc (count b)))))))))

(defn closest
  "Returns the string in `candidates` that is most similar to `text`, or nil
  if none is similar enough to be a likely typo."
  [text candidates]
  (let [limit (min 3 (max 1 (quot (count text) 3)))]
    (->> candidates
         (remove #(= % text))
         (map (fn [candidate] [(distance text candidate) candidate]))
         (filter (fn [[d _]] (and (<= d limit) (< d (count text)))))
         (sort-by identity)
         first
         second)))
