# How Rasma works: a guided tour

This guide is for reading the code, not for using the language. It assumes you know what Rasma is for, and that you have not yet read the Clojure fluently. You do not need to understand everything. The goal is smaller and more useful: after this you should be able to **find where any behavior lives, change it safely, and know which tests protect it.**

Everything in this guide was produced by running the real code. The outputs are real, and the code excerpts are copied from the files, not retyped.

**How to read it.** In order, one part at a time. Parts 1 to 3 need no Clojure. Part 4 teaches only the Clojure that this project uses. Part 5 walks through the files. The exercises in part 8 are the best way to make it stick.

---

## 1. The 60-second version

Rasma takes a text file, checks it, and produces either a **model** (a tidy description of the interface) or a **list of errors**. Later it will turn the model into GtkBuilder XML.

```
 text file
    |
    |   reader          (reader.clj)
    v
 forms: a tree of the brackets and words, each remembering where it was
    |
    |   analyzer        (analyzer.clj, with sugar.clj helping)
    v
 model: objects, properties, children, menus, ...
        or: errors (plain data, not sentences)
              |
              |   render   (render.clj)
              v
         sentences for people, with the source line and a caret
```

Five ideas explain most of the design. Keep them in mind and the code will make more sense:

1. **Everything is data.** Maps, vectors, keywords, strings. There are no objects with hidden state.
2. **Nothing is changed in place.** A function takes a value and returns a new one. The old one is untouched.
3. **Errors are values.** An error is a small map that says what went wrong and where. A different file turns it into a sentence.
4. **Each stage has one job** and knows nothing about the stages after it.
5. **Everything remembers where it came from.** Every piece of data carries a *span*: the line and column where it started and ended in your file. That is how error messages can point at the exact spot.

---

## 2. One example, traced through every stage

Here is a small file. This is `example.rsm`:

```clojure
(using Gtk 4.0)

(Gtk.Box
  :orientation vertical
  (margins :block 12)
  (Gtk.Label :label (_ "Hello")))
```

### Stage 1: the reader walks along the text with a "finger"

The reader keeps a small map: the whole text, plus where its finger is. Reading `"(a b)"`, step by step (real output):

```
start                {:position 0, :line 1, :column 1}
after one advance    {:position 1, :line 1, :column 2}  <- looking at "a"
after two advances   {:position 2, :line 1, :column 3}  <- looking at " "
the first reader is unchanged: {:position 0, :line 1, :column 1}
```

Notice the last line. `advance` did not move the old finger. It returned a *new* map with the finger moved, and the old one is still there. This is idea 2 from above. It is also why the code can say "remember where this word started" so easily: it simply keeps the old map.

A newline resets the column and bumps the line:

```
after 'a' and the newline: {:position 2, :line 2, :column 1}
```

### Stage 2: the result is a tree of forms

Run `clojure -M -m rasma.core --ast example.rsm` to see it. Every line is a node, with its kind, its value and where it sits in the file (`line:column-line:column`):

```
list [1:1-1:16]
  symbol using [1:2-1:7]
  symbol Gtk [1:8-1:11]
  float 4.0 [1:12-1:15]
list [3:1-6:34]
  symbol Gtk.Box [3:2-3:9]
  keyword :orientation [4:3-4:15]
  symbol vertical [4:16-4:24]
  list [5:3-5:22]
    symbol margins [5:4-5:11]
    keyword :block [5:12-5:18]
    integer 12 [5:19-5:21]
  list [6:3-6:33]
    symbol Gtk.Label [6:4-6:13]
    keyword :label [6:14-6:20]
    list [6:21-6:32]
      symbol _ [6:22-6:23]
      string "Hello" [6:24-6:31]
```

At this point the computer knows nothing about GTK. It only knows brackets, words, numbers and where they are. `(margins :block 12)` is just a list with a symbol, a keyword and a number.

### Stage 3: the analyzer gives the tree meaning

Run `clojure -M -m rasma.core --model example.rsm`. This is the real output, in full:

```
{:usings [{:library "Gtk", :version "4.0"}],
 :objects
 [{:properties
   [{:name "orientation", :value {:kind :symbol, :value vertical}}
    {:name "margin-top",
     :value {:kind :integer, :value 12},
     :from "margins"}
    {:name "margin-bottom",
     :value {:kind :integer, :value 12},
     :from "margins"}],
   :tags [],
   :children
   [{:properties
     [{:name "label",
       :value
       {:kind :translatable,
        :text "Hello",
        :context nil,
        :comments nil}}],
     :tags [],
     :children [],
     :relations [],
     :type "Gtk.Label",
     :id nil,
     :kind :object,
     :origin :library,
     :templates [],
     :signals []}],
   :relations [],
   :type "Gtk.Box",
   :id nil,
   :kind :object,
   :origin :library,
   :templates [],
   :signals []}],
 :menus [],
 :template nil}
```

Things to notice:

- `(Gtk.Box ...)` became an **object** with `:type "Gtk.Box"`, a list of `:properties` and a list of `:children`.
- `(Gtk.Label ...)` is a child of the box, because it appears inside it.
- `(margins :block 12)` **disappeared**. It was *expanded* into two ordinary properties, `margin-top` and `margin-bottom`. Each remembers `:from "margins"`, so an error message can say where it came from.
- `(_ "Hello")` became a `:translatable` value.
- Every object has the same set of slots (`:tags`, `:relations`, `:templates`, `:signals`...), even when they are empty. That is on purpose: later code never has to ask "does this key exist?", it just looks at the list. It makes the output longer, not more complicated.

### Stage 4: when something is wrong, you get an error as data

This is `broken.rsm`:

```clojure
(using Gtk 4.0)

(Gtk.Box
  :spacing)
```

The analyzer does not produce a sentence. It produces this (real output):

```clojure
{:keyword "spacing",
 :kind :missing-value,
 :span #rasma.ast.Span{:start-offset 28, :end-offset 36,
                       :start-line 4, :start-column 3,
                       :end-line 4, :end-column 11}}
```

Three things: **what** went wrong (`:kind`), **where** (`:span`: line 4, columns 3 to 11, which is exactly the word `:spacing`), and the **details** that a message will need (`:keyword`). Then `render.clj` turns that map into words:

```
-- MISSING VALUE ---------------------------------------------------- broken.rsm

The keyword `:spacing` has no value after it:

4|   :spacing)
     ^^^^^^^^

Every keyword needs exactly one value, like `:spacing 12`.
```

That separation is the heart of the design. The analyzer decides *what is wrong*. The renderer decides *how to say it*. You can improve the wording without touching any rule, and change a rule without touching any wording.

---

## 3. The map of the code

Counts are lines of code. Each source file has a matching test file in `test/rasma/`.

| File | Lines | Its one job |
|---|---:|---|
| `ast.clj` | 58 | The shape of a node and a span. Also prints a tree for debugging. |
| `errors.clj` | 65 | How an error is built. Its comment is the **list of every error kind**. |
| `suggest.clj` | 46 | "Did you mean ...?": finds the closest name to a typo. |
| `reader.clj` | 391 | Text to forms. Strings, numbers, brackets, comments, and the lexical errors. |
| `options.clj` | 69 | Reads `:keyword value` pairs from a form. Shared by two other files. |
| `sugar.clj` | 202 | The shorthand forms `margins`, `styles` and `setters`, expanded into core forms. |
| `analyzer.clj` | 940 | **All the language rules.** Forms to model. The biggest file. |
| `render.clj` | 423 | Error data to readable sentences, with the source line and caret. |
| `compiler.clj` | 44 | Runs the stages in order and returns data. Never prints. |
| `core.clj` | 126 | The command line. The only file that reads files, prints, or exits. |

A rule of thumb for finding things:

- *"The text is read wrongly"* is `reader.clj`.
- *"The language should accept or reject X"* is `analyzer.clj`.
- *"The message says the wrong thing"* is `render.clj`.
- *"This shorthand should expand differently"* is `sugar.clj`.

### A suggested reading order

| Step | File | Time | What to get out of it |
|---|---|---|---|
| 1 | `ast.clj` | 10 min | What a node and a span look like. |
| 2 | `errors.clj` | 10 min | An error is a map with `:kind` and `:span`. Read the comment: it lists every kind. |
| 3 | `compiler.clj` | 10 min | The whole pipeline in 44 lines. |
| 4 | `reader.clj`, first 100 lines | 30 min | The "finger" model (part 5). |
| 5 | `sugar.clj` | 30 min | A small, complete example of the whole pattern. |
| 6 | `analyzer.clj` | two sittings | Part 5 has a map for it. |
| 7 | `render.clj` | 30 min | A table of messages. Mostly easy once you have seen three. |
| 8 | `core.clj` | 10 min | Arguments in, text out. |

---

## 4. Clojure in ten minutes (only what this project uses)

You can skip this part if you know Clojure. Every example below is copied from the project.

### Data

```clojure
[1 2 3]             ; a vector: an ordered list
{:a 1 :b 2}         ; a map: keys to values
:spacing            ; a keyword: a name, usually used as a key
"text"              ; a string
```

A node in the tree is a map-like thing. You read a field with the field name in front: `(:kind node)`, `(:span node)`. The same works for any map: `(:position reader)`.

### Nothing changes in place

`(assoc m :a 1)` does not change `m`. It returns a new map. That is the whole trick behind the reader's "finger":

```clojure
(defn- advance
  "Moves the finger one character forward.

  `:position` counts Java chars (so it can be used with `subs`), while
  `:column` counts characters as a person sees them: an emoji is two
  Java chars but one column. A tab is one column. A line break (see
  `line-break?`) starts a new line."
  [reader]
  (if-let [character (current-char reader)]
    (let [code-point (.codePointAt ^String (:source reader)
                                   (:position reader))
          width (Character/charCount code-point)
          break? (line-break? reader)]
      (-> reader
          (update :position + width)
          (update :line #(if break? (inc %) %))
          (update :column #(if break? 1 (inc %)))))
    reader))
```

Read it from the middle. `(-> reader (update :position + width) ...)` means "take the reader, make a new one with `:position` increased, then a new one with the line updated, then the column". `->` just passes the result of each step into the next. The last line, `reader`, is what you get back if there was nothing left to read.

### A function returns its last expression

There is no `return`. The value of the last expression is the result. `defn-` means private to the file, and `defn` means public.

### Destructuring: taking a value apart in the argument list

```clojure
(let [[remaining property] (read-property ctx items)] ...)   ; a vector of two things
(fn [{:keys [kind closer]}] ...)                             ; pull keys out of a map
```

Functions often return **two things in a vector**, such as "the rest of the input" and "what I built". The caller takes them apart in one line.

### Choosing: `cond`, `if-let`, `when-let`

`cond` is a list of "if this, then that". The first true test wins:

```clojure
(defn- read-form
  "Reads one form. The reader must be on the first character of a form:
  not on whitespace, a comment or the end of the text."
  [reader]
  (let [character (current-char reader)]
    (cond
      (= character \")
      (read-string-literal reader)

      (contains? collection-delimiters character)
      (read-collection reader)

      (contains? closing-characters character)
      (throw (errors/error :unexpected-closer
                           (span-between reader (advance reader))
                           {:character (str character)}))

      (contains? unsupported-start-characters character)
      (throw (errors/error :unsupported-syntax
                           (span-between reader (advance reader))
                           {:character (str character)}))

      :else
      (read-atom reader))))
```

`if-let` and `when-let` mean "if this exists, give it a name and use it". In `advance` above, `(if-let [character (current-char reader)] ...)` means: if there is a current character, go on; otherwise return the reader unchanged.

### Repeating: `loop` and `recur`

Clojure has no `while`. You write a `loop`, and `recur` means "go round again with these new values":

```clojure
(defn- read-token
  [reader]
  (let [start (:position reader)]
    (loop [reader reader]
      (let [character (current-char reader)]
        (if (or (nil? character)
                (delimiter? character))
          [reader (subs (:source reader) start (:position reader))]
          (recur (advance reader)))))))
```

Read it as: "keep a position; look at the character; if it is the end of a word, stop and return the word; otherwise go round again with the finger moved one step."

### Atoms: a box you can put things into

Almost everything above is "return a new value". The analyzer has one exception, on purpose. It finds errors *deep* inside nested forms, and passing a list of errors back up through every function would be clumsy. So it keeps a box, called an **atom**, and drops errors into it:

```clojure
(defn- report!
  "Records an error and returns nil, so callers can use it as a value."
  [ctx kind span data]
  (swap! (:errors ctx) conj (errors/error-map kind span data))
  nil)
```

`swap!` means "change what is in the box by applying this function". `(:errors ctx)` is the box, kept inside a map called `ctx` ("context") that is passed to the functions. `conj` adds to the end. The function returns `nil` on purpose, so callers can write `(report! ...)` as the last thing in a branch.

### Multimethods: a table of functions

`render.clj` has a function `describe` that behaves differently depending on the error's `:kind`. Each kind gets its own definition:

```clojure
(defmethod describe :missing-value
  [{:keys [span keyword]}]
  {:title "MISSING VALUE"
   :parts [(str "The keyword `:" keyword "` has no value after it:")
           [:excerpt span]
           (str "Every keyword needs exactly one value, like `:" keyword " 12`.")]})
```

`defmulti describe :kind` says "look at the `:kind` key". Each `defmethod` is one row of the table. To add a message for a new error, you add one more `defmethod`.

### Regular expressions

`(re-matches #"[^.]+\.[^.]+" text)` checks whether the *whole* text matches the pattern, and returns the pieces. You will see it in the number checks and in names like `box.orientation`.

---

## 5. A tour of the files

### `ast.clj` and `errors.clj`: the shapes of things

A **span** says where something is: `start-offset`, `end-offset`, `start-line`, `start-column`, `end-line`, `end-column`. A **node** has a `kind` (`:symbol`, `:keyword`, `:string`, `:list`...), a `value`, and a `span`. Inside a `:list` node, the `value` is a vector of more nodes. That is the tree.

An error is built here:

```clojure
(defn error-map
  "The data of an error. `kind` and `span` always win over `data`."
  [kind span data]
  (merge data {:kind kind :span span}))
```

`merge` combines two maps, and the second one wins. So whatever extra details an error carries, `:kind` and `:span` are always correct.

### `reader.clj`: the finger

The state is `{:source "the text" :position 0 :line 1 :column 1}`. Four small functions do the real work:

- `current-char`: what is under the finger? It returns nothing at the end of the text.
- `advance`: move the finger one step, keeping the line and column right (shown above).
- `skip-whitespace`: move past spaces, commas and `;` comments.
- `read-token`: collect characters until a separator (shown above).

Then the reading functions build on those, from small to big:

- `classify-token` decides whether a word is a number, a keyword, a boolean or a symbol.
- `read-atom` reads one word and makes a node with its span.
- `read-string-literal` reads a string with its escapes.
- `read-collection` reads `( ... )`, `[ ... ]` or `{ ... }`.
- `read-form` looks at the first character and chooses which of the above to use (shown above).
- `read-all` is the public entry point: it reads every form in the file.

When the reader meets something wrong, it **throws** an error and stops. That is deliberate: one missing bracket can make everything after it look wrong, so it is better to stop and report it once.

**To skip at first:** `keyword-problem` and the number range checks. They are exact, but they only matter after you understand the rest.

### `compiler.clj`: the pipeline

The whole file is tiny:

```clojure
(def ^:private stages
  [read-stage
   analyze-stage])
```

```clojure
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
```

`stages` is a list of two functions. `reduce` runs them one after another, each one adding to a map. If a stage reports errors, the pipeline stops. If the reader throws an error, `compile-source` catches it and turns it into `{:errors [...]}`. When the emitter arrives, it will be a third entry in that list.

### `sugar.clj`: a small, complete pattern

If you read one file after the reader, read this one. It is short and shows how a rule works from start to finish.

`margins` has a table that says, for each side, which options can set it, from the most general to the most specific:

```clojure
(def ^:private margin-sides
  "Each side, with the options that set it from the most general to the most
  specific."
  [[:top [:all :block :top]]
   [:bottom [:all :block :bottom]]
   [:start [:all :inline :start]]
   [:end [:all :inline :end]]])
```

And the function that uses the table:

```clojure
(defn- expand-margins
  [node report]
  (let [parsed (options/parse report "margins" (rest (:value node)) margin-spec)]
    (cond
      (nil? parsed)
      nil

      (empty? parsed)
      (malformed report node "margins" "(margins :all 12)")

      :else
      {:items (vec
               (mapcat
                (fn [[side deciding]]
                  (when-let [value-node (some parsed (reverse deciding))]
                    [(assoc (keyword-node (str "margin-" (name side))
                                          (:span (:option-key value-node)))
                            :from "margins")
                     (dissoc value-node :option-key)]))
                margin-sides))
       :refs []})))
```

How to read `expand-margins`:

1. `options/parse` reads the `:keyword value` pairs and reports problems.
2. For each side in the table, `(some parsed (reverse deciding))` picks the **most specific** option that was given. For `:top` it tries `:top`, then `:block`, then `:all`.
3. For each side that has a value, it builds a pair: a keyword node like `:margin-top`, and the value.
4. The result is a list of nodes. They are not properties yet. They are *forms*, exactly as if the user had written `:margin-top 12 :margin-bottom 12` by hand.

That last point is the design. The analyzer takes those nodes and analyzes them **in place of the shorthand**, so everything after this point treats them like any other property. This is why the compiler does not need to know that `margins` exists.

### `analyzer.clj`: the big one

940 lines sounds like a lot, but it has a shape. Read it **from the bottom up**, because the entry point is at the bottom and each function calls ones above it.

The entry point:

```clojure
(defn analyze
  "Analyzes the forms the reader produced. `source` is the text they came
  from. Returns {:model model} or {:errors [error-data ...]}."
  [forms source]
  (let [file-doc (make-doc false)
        ctx {:source source
             :errors (atom [])
             :first-content (atom nil)
             :using-failed (atom false)
             :docs (atom [file-doc])
             :doc file-doc}
        model (analyze-top-level ctx forms)
        _ (check-gtk-declared! ctx model)]
    (if (seq @(:errors ctx))
      {:errors (in-source-order @(:errors ctx))}
      (let [problems (reference-errors ctx)]
        (if (seq problems)
          {:errors (in-source-order problems)}
          {:model model})))))
```

Three ideas to take from this function:

1. **`ctx`** is a map of boxes (atoms) that collect things as the analysis walks the file: the errors, the ids that were defined, and so on.
2. **`analyze-top-level`** does the real walk. Then `check-gtk-declared!` adds one more rule.
3. **Two phases.** If there are structure errors, those are returned and nothing else. Only when the structure is clean does it check the references (`reference-errors`: "this id does not exist"). That avoids a pile of confusing follow-on errors from one mistake.

Going down from there, the path of a normal object is:

```
analyze
  -> analyze-top-level          one pass over the forms in the file
    -> analyze-top-level-list   "what kind of form is this?" using / template / menu / object
      -> analyze-object         a type name, then the body
        -> analyze-body         THE HEART: the loop over everything inside an object
```

Here is the heart:

```clojure
(defn- analyze-body
  "Analyzes what is inside an object or a template: properties, children,
  relations, signals, tags and nested templates."
  [ctx items template?]
  (loop [items items
         model empty-body]
    (if (empty? items)
      model
      (let [item (first items)]
        (cond
          (kind? item :keyword)
          (let [option (:value item)]
            (cond
              (= option :id)
              (let [[remaining id-node] (read-symbol-value ctx items)]
                (recur remaining (add-id ctx model id-node item)))

              (and template? (= option :extends))
              (let [[remaining parent-node] (read-symbol-value ctx items)
                    info (when parent-node (type-info (text-of parent-node)))]
                (when (and parent-node (not info))
                  (report! ctx :invalid-type-name (:span parent-node)
                           {:name (text-of parent-node) :where :extends}))
                (recur remaining
                       (if info
                         (assoc model :extends info :extends-span (:span parent-node))
                         model)))

              :else
              (let [[remaining property] (read-property ctx items)]
                (recur remaining (add-property ctx model property)))))

          (and (kind? item :list) (sugar/sugar-form? (head-name item)))
          (let [result (sugar/expand (head-name item) item
                                     (fn [kind span data]
                                       (report! ctx kind span data)))]
            (doseq [{:keys [name span]} (:refs result)]
              (add-ref! ctx name span))
            ;; the expansion is analyzed in place of the form
            (recur (concat (:items result) (rest items)) model))

          (kind? item :list)
          (recur (rest items) (analyze-list-item ctx item model))

          (kind? item :map)
          (do (report! ctx :map-not-supported (:span item) {})
              (recur (rest items) model))

          :else
          (do (report! ctx :unexpected-form (:span item)
                       {:found (:kind item) :where :object})
              (recur (rest items) model)))))))
```

How to read `analyze-body`:

- It is a `loop` with two things in hand: **`items`** (what is left to look at) and **`model`** (what has been built so far). `recur` goes round again with an updated pair.
- Each pass looks at the first item and decides what it is. There are five cases, in order:
  1. A **keyword**: it is `:id`, or `:extends` (in a template), or an ordinary property such as `:spacing 12`. A keyword and its value are two items, so those branches go round again with *two items removed*.
  2. A **list whose head is a shorthand name**: expand it, and put the expansion back at the front of `items`. This is the line `(concat (:items result) (rest items))`.
  3. **Any other list**: a child object, a relation, a signal, a tag. `analyze-list-item` decides which.
  4. A **map**: not allowed here, so an error is reported.
  5. **Anything else**: an error saying it was not expected here.
- Errors do not stop the loop. They are reported into the box, and the loop carries on, so that you can see *all* the problems in one run.

`add-id` is a good small example of how a single rule is written. It is worth reading line by line:

```clojure
(defn- add-id
  [ctx model id-node key-node]
  (cond
    (nil? id-node)
    model

    (:id model)
    (do (report! ctx :duplicate-property (:span key-node)
                 {:name "id" :first-span (:id-span model)})
        model)

    ;; `template` is how a binding refers to the template being defined
    (= "template" (text-of id-node))
    (do (report! ctx :reserved-id (:span id-node) {:id "template"})
        model)

    :else
    (do (register-id! ctx (text-of id-node) (:span id-node))
        (assoc model :id (text-of id-node) :id-span (:span id-node)))))
```

It is a `cond` of checks. "No id given: nothing to do. Already has an id: report a duplicate. The id is `template`: report that it is reserved. Otherwise: register it and store it on the model."

**To skip at first:** menus, tags and templates. They repeat patterns that you will already have seen in `analyze-body` and `add-id`. Read the rest only when you want to change one of them.

### `render.clj`: sentences

Three parts:

- `describe` (shown above) is the table of messages. Each returns a title and a list of parts. A part is either a paragraph, or `[:excerpt span]`, which means "show the source line here".
- `excerpt` draws the source line and the carets underneath. It copies tabs into the padding, and counts characters the same way the reader does, so the carets line up:

```clojure
(defn- excerpt
  "Shows the source line a span starts on, with carets under the span.
  A span that continues on later lines is underlined to the end of its
  first line. Tabs in the source line are copied into the padding, so the
  carets stay under the right characters."
  [lines span]
  (let [line-number (:start-line span)
        line (get lines (dec line-number) "")
        characters (code-points line)
        start-column (:start-column span)
        end-column (if (= (:end-line span) line-number)
                     (:end-column span)
                     (inc (count characters)))
        before (take (dec start-column) characters)
        padding (str (apply str (map #(if (= % "\t") "\t" " ") before))
                     (apply str (repeat (- (dec start-column) (count before))
                                        " ")))
        carets (apply str (repeat (max 1 (- end-column start-column)) "^"))
        gutter (str line-number "| ")
        blank-gutter (apply str (repeat (count gutter) " "))]
    (str gutter line "\n" blank-gutter padding carets)))
```

- `render-error` puts the header, the parts and the excerpts together, and `render-errors` handles several, with the "and 3 more not shown" footer.

### `core.clj`: the command line

`parse-args` turns the arguments into options. `run` returns a map `{:exit 0 :out "..." :err "..."}` and does **not** print, so it can be tested. Only `-main`, at the bottom, prints and exits. If you ever wonder "where does the program print?", the answer is one function.

---

## 6. Exploring at the REPL

The REPL is the best way to learn: you try small things and see the result at once. In CIDER, put this in a scratch buffer and evaluate each form with `C-c C-e`. Every line below was run for this guide.

```clojure
(require '[clojure.string :as string]
         '[rasma.ast :as ast]
         '[rasma.reader :as reader]
         '[rasma.analyzer :as analyzer]
         '[rasma.compiler :as compiler]
         '[rasma.render :as render])

(def source "(using Gtk 4.0)\n(Gtk.Box :spacing 12)")

;; 1. text -> forms (the tree)
(def forms (reader/read-all source))
(println (string/join "\n" (map ast/format-tree forms)))

;; 2. forms -> model
(analyzer/strip-spans (:model (analyzer/analyze forms source)))

;; 3. both stages at once: look at the keys of the result
(keys (compiler/compile-source source))        ;=> (:forms :model)

;; 4. an error, as data
(def broken "(using Gtk 4.0)\n(Gtk.Box :spacing)")
(def errors (:errors (compiler/compile-source broken)))
(first errors)

;; 5. the same error, as words
(println (render/render-error (first errors) broken {:file "broken.rsm"}))

;; 6. private functions need #' in front
(#'reader/advance (#'reader/make-reader "(a b)"))
;;=> {:source "(a b)", :position 1, :line 1, :column 2}

;; 7. several errors in one run
(mapv :kind (:errors (compiler/compile-source
                       "(using Gtk 4.0)\n(Gtk.Box :a)\n(Gtk.Box :b)")))
;;=> [:missing-value :missing-value]
```

A good habit: when you do not understand a function, call it with a tiny input in the REPL and look at what comes back. That is faster than reading.

---

## 7. How to read a test

The tests are **examples**. To learn what a function does, find its test. Here is the helper that most analyzer tests use, and one test that uses it:

```clojure
(defn- model-of
  "The model without spans, to make it easy to compare."
  [source]
  (let [result (analyze-source source)]
    (assert (:model result) (pr-str (:errors result)))
    (analyzer/strip-spans (:model result))))
```

```clojure
(defn- errors-of
  [source]
  (:errors (analyze-source source)))
```

```clojure
(defn- properties-of
  "The properties of the first object in `source`, as [name value] pairs."
  [source]
  (mapv (juxt :name (comp :value :value))
        (:properties (first (:objects (model-of source))))))
```

```clojure
(deftest margins-for-every-side
  (is (= [["margin-top" 12] ["margin-bottom" 12] ["margin-start" 12] ["margin-end" 12]]
         (properties-of "(Gtk.Box (margins :all 12))"))))
```

Read the test as a sentence: "for `(Gtk.Box (margins :all 12))`, the properties of the box are these four." `is` checks that two things are equal.

A reader test, to see the finger idea in a test:

```clojure
(deftest advancing-over-an-emoji
  (let [state (#'reader/make-reader "a\uD83D\uDE00b")
        after-a (#'reader/advance state)
        after-emoji (#'reader/advance after-a)
        after-b (#'reader/advance after-emoji)]
    (is (= 1 (:position after-a)))
    (is (= 2 (:column after-a)))
    ;; the emoji is two Java chars but only one column
    (is (= 3 (:position after-emoji)))
    (is (= 3 (:column after-emoji)))
    (is (= \b (#'reader/current-char after-emoji)))
    (is (= 4 (:position after-b)))
    (is (= 4 (:column after-b)))))
```

Some tests, called **golden tests**, in `render_test.clj`, compare the whole rendered message with a saved copy. If you change the wording of a message, the matching golden test fails and shows you the difference. That is not a bug in your change: it is the test asking, "did you mean to change this?"

To run everything: `clojure -M:test`. To run one file's tests from the REPL: `(require 'rasma.analyzer-test) (clojure.test/run-tests 'rasma.analyzer-test)`.

---

## 8. Exercises

Each one is small and checked by the tests. Do them on a scratch branch so nothing needs to stay.

1. **Look at your own file (5 minutes).** Run `clojure -M -m rasma.core --model your-file.rsm` and find where each of your properties went. Then run it with `--ast` and compare the two outputs.

2. **Change a message (10 minutes).** In `render.clj`, change the words of the `:missing-value` message. Run the tests. Find which golden test fails, and read the difference it shows. Then update the expected text in the test, or revert.

3. **Add an alias (20 minutes).** Make `(margins :vertical 12)` mean the same as `:block`. You will touch the `margin-spec` map and two rows of `margin-sides`, and then add a test next to `margins-for-the-axes`. What should happen if someone gives both `:block` and `:vertical`? Decide, and make a test say so.

4. **Close a real gap (30 minutes).** Today this is accepted without complaint: `(template T :extends Gtk.Box :extends Gtk.Window)`. The second value silently replaces the first. Compare the `:extends` branch in `analyze-body` with `add-id`, which already reports a duplicate `:id` using `:duplicate-property`. Make `:extends` do the same, and add a test in `analyzer_test.clj`.

5. **Add a whole new error (45 minutes).** Today `(using Gtk 4.0)` followed by `(using Gtk 3.0)` is accepted. Add an error for a library declared twice. This takes you through every place an error lives: add the kind to the comment in `errors.clj`, report it in `analyzer.clj` (in the `using` branch of `analyze-top-level-list`), add a message in `render.clj`, and add tests. When you have done it once, you can add any error.

When you are stuck, a useful question is "what is the smallest input that shows this?" Put it in the REPL.

---

## 9. Why some things look complicated

- **The analyzer is big because it is the only home of the language rules.** Each rule in the spec is roughly one function, and menus, tags and templates repeat the same few patterns. The size is not the same as depth. Before the GIR work (Step B) it is worth splitting it into a few files so that it does not grow further. That is a planned refactor and does not change behavior.
- **The atoms in the analyzer are a deliberate shortcut.** Returning errors up through every function is the "purer" way, but it adds a lot of plumbing. If the shortcut ever gets in the way, it can be replaced in one place.
- **Some small helpers appear in two files** (`kind?`, for example). That is tolerable for now and could be gathered later.
- **The error messages look long in `render.clj`** because there are about thirty kinds. Each is short and independent. You never need to read all of them.

---

## 10. Small gaps found in review

Two outside reviews of the project were checked against the real code. These items are real and are still open:

| Gap | Status |
|---|---|
| A duplicate `:extends` in a template is silently accepted | Open (exercise 4) |
| A library declared twice, or with conflicting versions, is accepted | Open (exercise 5) |
| The complete-example test fixture still uses the old `:styles [title-1]` | Open: the fixture should follow `docs/spec.md` |
| The command line prints `OK:` for a file that is only *structurally* valid | Open: the wording should say so, since GTK-level checks come later |
| `:duplicate-option` and `:duplicate-attribute` are near-duplicates | Minor, could be merged |

These claims from the reviews were checked and found **not** to be problems: that `setters` misses duplicate keys (it catches them), and that the caret code mishandles emoji (it counts them correctly).

---

## 11. Words used in this project

- **Form:** one piece of Rasma syntax: a word, a number, a string, or a bracketed group.
- **AST** ("abstract syntax tree"): the tree of forms the reader produces. Brackets and words, with no GTK meaning yet.
- **Node:** one item in that tree.
- **Span:** the line and column where a node starts and ends.
- **Model:** what the analyzer builds: objects, properties, menus, with GTK-level meaning.
- **Stage:** one step of the pipeline: read, then analyze, and later emit.
- **Sugar / shorthand:** a form that expands into simpler core forms.
- **Atom:** a box that holds a value you can update (used by the analyzer to collect errors).
- **Golden test:** a test that compares a whole output with a saved copy.
- **REPL:** a prompt where you evaluate code and see the result immediately.
