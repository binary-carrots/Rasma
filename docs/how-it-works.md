# How Rasma works: a guided tour

This guide is for reading the code, not for using the language. It assumes you know what Rasma is for, and that you do not yet read Rust fluently. You do not need to understand everything. After this you should be able to **find where any behavior lives, change it safely, and know which tests protect it.**

The outputs come from running the real program, and the code excerpts are copied from the files.

**How to read it.** In order, one part at a time. Parts 1 to 3 need no Rust. Part 4 teaches only the Rust that this project uses. Part 5 walks through the files. The exercises in part 8 are the best way to make it stick.

---

## 1. The 60-second version

Rasma takes a text file, checks it, and produces either **GtkBuilder XML** or a **list of errors**. In between it builds a **model**, a tidy description of the interface.

```
 text file
    |
    |   reader          (reader.rs)
    v
 forms: a tree of the brackets and words, each remembering where it was
    |
    |   analyzer        (the analyzer/ folder)
    v
 model: objects, properties, children, menus, ...
    |   or: errors (plain data, not sentences)
    |         |
    |         |   message, render   (message.rs, render.rs)
    |         v
    |    sentences for people, with the source line and a caret
    |
    |   checker         (the checker/ folder)
    v
 the same model, compared with what the types of GTK have
    |   or: errors, as above
    |
    |   linter          (the linter/ folder) only adds warnings
    |
    |   emitter         (the emitter/ folder)
    v
 GtkBuilder XML
```

Five ideas explain most of the design:

1. **The types say what is possible.** A node is one of ten kinds, an error is one of about seventy. If you forget to handle one, the program does not compile.
2. **Errors are values.** An error says what went wrong and where. A different file turns it into a sentence.
3. **The analyzer keeps going.** It writes problems down and carries on, so you see all of them in one run.
4. **Each stage has one job** and knows nothing about the stages after it.
5. **Everything remembers where it came from.** Every piece of data carries a *span*: where it started and ended in your file. That is how messages can point at the exact spot.

---

## 2. One example, traced through every stage

This is `example.rsm`:

```clojure
(using Gtk 4.0)

(Gtk.Box
  :orientation vertical
  (margins :block 12)
  (Gtk.Label :label (_ "Hello")))
```

### Stage 1: the reader walks along the text with a "finger"

The reader holds the whole text and a position: how many bytes in, which line, which column. Reading `(a b)`:

```
start                offset 0, line 1, column 1   <- looking at "("
after one advance    offset 1, line 1, column 2   <- looking at "a"
after two advances   offset 2, line 1, column 3   <- looking at " "
```

A line break moves to the next line and sets the column back to 1. To remember where a word started, the code copies the position before moving on.

`offset` counts bytes, because that is how Rust cuts text into pieces. `column` counts characters, because that is what people see. An emoji is four bytes but one column.

### Stage 2: the result is a tree of forms

Run `cargo run -- --ast example.rsm`. Every line is a node, with its kind, its value and where it sits in the file (`line:column-line:column`):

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

At this point the computer knows nothing about GTK. `(margins :block 12)` is just a list with a symbol, a keyword and a number.

### Stage 3: the analyzer gives the tree meaning

Run `cargo run -- --model example.rsm`:

```
{:usings [{:library "Gtk", :version "4.0"}]
 :translation-domain nil
 :objects [{:kind :object
            :library "Gtk"
            :type "Box"
            :id nil
            :properties [{:name "orientation"
                          :value {:kind :symbol, :value vertical}}
                         {:name "margin-top"
                          :value {:kind :integer, :value 12}
                          :from "margins"}
                         {:name "margin-bottom"
                          :value {:kind :integer, :value 12}
                          :from "margins"}]
            :children [{:kind :object
                        :library "Gtk"
                        :type "Label"
                        :id nil
                        :properties [{:name "label"
                                      :value {:kind :translatable
                                              :text "Hello"
                                              :context nil
                                              :comments nil}}]
                        :children []
                        :relations []
                        :signals []
                        :tags []
                        :templates []}]
            :relations []
            :signals []
            :tags []
            :templates []}]
 :menus []
 :template nil}
```

Things to notice:

- `(Gtk.Box ...)` became an **object** with a library, a type, a list of properties and a list of children.
- `(margins :block 12)` **disappeared**. It became two ordinary properties, `margin-top` and `margin-bottom`. Each remembers `:from "margins"`, so a message can say where it came from.
- `(_ "Hello")` became a `:translatable` value.
- Every object has the same slots, even when they are empty, so later code never has to ask whether a slot exists.

### Stage 4: when something is wrong, you get an error as data

This is `broken.rsm`:

```clojure
(using Gtk 4.0)

(Gtk.Box
  :spacing)
```

The analyzer does not produce a sentence. It produces this value:

```rust
Error {
    kind: ErrorKind::MissingValue { keyword: "spacing", expected: None },
    span: /* line 4, columns 3 to 11: the word `:spacing` */,
}
```

It says **what** went wrong, **where**, and the **details** a message will need. Then `message.rs` finds the words for it, and `render.rs` shows them in the terminal:

```
-- MISSING VALUE ---------------------------------------------------- broken.rsm

The keyword `:spacing` has no value after it:

4|   :spacing)
     ^^^^^^^^

Every keyword needs one value, like `:spacing 12` or `:label "Hello"`.
```

That separation is the heart of the design. You can improve the wording without touching any rule, and change a rule without touching any wording.

---

## 3. The map of the code

| File | Its one job |
|---|---|
| `ast.rs` | The shape of a node and a span. Also prints a tree for debugging. |
| `syntax.rs` | The brackets, special forms and basic types of the language, such as `using` and `string`. |
| `error.rs` | **The list of every error kind**, and the small types that describe them. |
| `warning.rs` | **The list of every kind of warning**, and their names for `--hide`. |
| `reader.rs` | Text to forms. Strings, numbers, brackets, comments. |
| `model.rs` | The shape of the model. |
| `model/print.rs` | Prints the model for `--model`. |
| `analyzer/mod.rs` | The entry point, and what the other analyzer files share. |
| `analyzer/ids.rs` | The ids that are defined and the ones that are used. |
| `analyzer/top_level.rs` | The top level of a file, `using` and `translation-domain`. |
| `analyzer/object.rs` | **The heart:** objects, templates, properties, relations and signals. |
| `analyzer/value.rs` | Property values, `(_ ...)` and `(bind ...)`. |
| `analyzer/names.rs` | The rules for the names of types, templates and tags, and spotting `object.property`, which is an error. |
| `analyzer/options.rs` | Reads `:keyword value` options from a form. |
| `analyzer/items.rs` | A small helper for walking through the arguments of a form. |
| `analyzer/shorthand.rs` | The shorthand forms for any widget: `margins`, `layout` and `styles`. |
| `analyzer/setter.rs` | `(set ...)` and `(unset ...)`: what a breakpoint changes. |
| `analyzer/strings.rs` | `(strings ...)`: the items of a list of strings. |
| `analyzer/widgets.rs` | `(widgets ...)`: the widgets of a size group. |
| `analyzer/offsets.rs` | `(offsets ...)`: the named levels of a level bar. |
| `analyzer/expression.rs` | Expressions: `(lookup ...)`, `(try ...)` and `(closure ...)`. |
| `analyzer/list_item.rs` | The templates of list items, inside a factory. |
| `analyzer/accessibility.rs` | `(accessibility ...)`, and the names GTK has for it. |
| `analyzer/condition.rs` | `(condition ...)`, with `and` and `or`: when a breakpoint applies. |
| `analyzer/mark.rs` | `(mark ...)`: the marks on a scale. |
| `analyzer/response.rs` | `(response ...)`: the buttons of a dialog. |
| `analyzer/size_group.rs` | Finds size groups that hold a widget and something inside it. |
| `analyzer/target.rs` | Action targets, on widgets and in menus. |
| `analyzer/tag.rs`, `analyzer/menu.rs` | `(tag ...)` and `(menu ...)`. |
| `emitter/mod.rs` | The entry point of the emitter, and the `<interface>`. |
| `emitter/object.rs` | Objects, templates, children and signals as XML. |
| `emitter/value.rs` | The values of properties as XML. |
| `emitter/tag.rs` | Custom tags as XML, and with them the shorthand forms. |
| `emitter/expression.rs` | Expressions as XML. |
| `emitter/list_item.rs` | The templates of list items, as documents inside a document. |
| `emitter/menu.rs` | Menus as XML. |
| `emitter/target.rs` | Action targets as the GVariant text GTK reads. |
| `emitter/names.rs` | The names GTK has for types: `Gtk.Box` to `GtkBox`. |
| `checker/mod.rs` | Compares the types, properties and signals in the model with those of the libraries. The only stage that knows about GIR. |
| `checker/ids.rs` | Finds every id, with the type of what it names. |
| `checker/expression.rs` | Follows the types through an expression, one step at a time. |
| `checker/type_names.rs` | Which type is meant by a name without its library. |
| `checker/value.rs` | Whether a property can hold the kind of value it gets. |
| `linter/mod.rs` | The entry point of the linter, which finds what could be better in a file without errors. |
| `linter/translation.rs` | Text for people that cannot be translated, and the names of the properties that hold it. |
| `linter/libraries.rs` | Libraries that are declared and never used. |
| `gir/mod.rs` | What the types of GTK and other libraries have. It uses nothing else from Rasma. |
| `gir/load.rs` | Finds the GIR files of the libraries. |
| `gir/parse.rs` | Reads one GIR file. |
| `xml.rs` | XML elements, escaping and indentation. |
| `output.rs` | Where the result goes, without destroying what people wrote. |
| `message.rs` | The words for every error and warning. |
| `render.rs` | Shows messages in a terminal, with the source line and carets, in 80 columns. |
| `suggest.rs` | "Did you mean ...?": finds the closest name to a typo. |
| `compiler.rs` | Runs the stages in order. The command line and other programs start here. |
| `cli.rs`, `main.rs` | The command line. `cli.rs` reads the file, and only `main.rs` prints. |
| `edn.rs` | Prints data for the debugging output. |

A rule of thumb for finding things:

- *"The text is read wrongly"* is `reader.rs`.
- *"The language should accept or reject X"* is the `analyzer/` folder.
- *"GTK has or does not have X"* is the `checker/` folder.
- *"The message says the wrong thing"* is `message.rs`. *"The message looks wrong"* is `render.rs`.

### A suggested reading order

1. `ast.rs`: what a node and a span look like.
2. `error.rs`: skim the `ErrorKind` list.
3. `compiler.rs`: the whole pipeline, on one screen.
4. `reader.rs`: start at `read_all`, at the top.
5. `model.rs`: the types the analyzer produces.
6. `analyzer/mod.rs`, `analyzer/top_level.rs`, then `analyzer/object.rs`.
7. `analyzer/shorthand.rs`: a small, complete example of adding a feature.
8. `message.rs`: a long table of messages. Easy once you have seen three.

---

## 4. The Rust this project uses

You can skip this part if you know Rust.

### Structs and enums: the shapes of data

A **struct** has all of its fields. An **enum** is exactly one of its variants, and a variant can carry data:

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Nil,
    Symbol(String),
    /// The name of a keyword, without the colon.
    Keyword(String),
    List(Vec<Node>),
    Vector(Vec<Node>),
    /// The entries, in the order they were written.
    Map(Vec<(Node, Node)>),
}
```

So a node is a string with some text, *or* an integer with a number, *or* a list with more nodes in it. `Vec<Node>` is a growable list of nodes. A map holds *pairs* of nodes, so a map with a missing value cannot exist after the reader.

### `match`: choosing

`match` looks at a value and picks the first pattern that fits. Patterns can also take the data out:

```rust
pub(super) fn variant_type(value: &Scalar) -> &'static str {
    match value.kind {
        ScalarKind::String(_) | ScalarKind::Symbol(_) => "s",
        ScalarKind::Integer(_) => "i",
        ScalarKind::Float(_) => "d",
        ScalarKind::Boolean(_) => "b",
    }
}
```

`|` means "or". The compiler checks that **every** variant is handled. If you add a kind of value to the language, it refuses to build until you have said which type GTK needs for it. This is the main reason the project is written in Rust.

### `Option` and `Result`: maybe, and success or failure

There is no `null`. A value that may be missing is an `Option`: either `Some(value)` or `None`. Something that can fail returns a `Result`: either `Ok(value)` or `Err(error)`.

`if let Some(x) = ...` means "if there is a value, call it `x`". `let Some(x) = ... else { ... }` means "take the value, or leave through the `else`".

### `?`: stop here if it failed

```rust
pub(super) fn target_attribute(
    &mut self,
    key: &Node,
    name: &str,
    items: &mut Items,
) -> Option<Attribute<Text>> {
    let value_node = self.value_of(key, name, Some(Expected::Target), items)?;
    Some(Attribute {
        name: name.to_string(),
        value: self.target(name, value_node)?,
        name_span: key.span,
        span: key.span.to(value_node.span),
    })
}
```

The `?` after `self.value_of(...)` means: if this is `None`, return `None` from the whole function right now. Otherwise, go on with the value. With a `Result` it does the same for errors.

### A function returns its last expression

There is no `;` after the last line of `target_attribute` above, so that expression is the result. `return` is only used to leave early.

### `&` and `&mut`: borrowing

`&Node` lets a function *look at* a node without taking it. `&mut Body` lets it *change* a body that belongs to someone else. `&mut self` means the method may change the thing it is called on. Reading a signature tells you what a function can change: anything without `mut` stays as it was.

`&str` is a view into some text, and `String` is text you own. `.to_string()` makes the second from the first.

### Lifetimes: `'a`

In `Reader<'a>`, the `'a` says "this holds a view into text that lives somewhere else". You can ignore it when reading. The compiler uses it to make sure the text is not thrown away too early.

### `impl`: functions that belong to a type

`impl Analyzer<'_> { fn tag(&mut self, ...) }` adds a method to `Analyzer`. Several files in `analyzer/` do this, each for its own part of the language, and they all share the same `Analyzer`. `pub(super)` means "visible to the other analyzer files".

---

## 5. A tour of the files

### `reader.rs`: the finger

Two methods do the basic work. `current` says what is under the finger, and `advance` moves it:

```rust
/// Moves one character forward, or nowhere at the end of the source. A
/// line break is `\n`, `\r\n` or a lone `\r`. The pair counts once, at
/// its `\n`.
fn advance(&mut self) {
    let mut characters = self.rest().chars();
    let Some(character) = characters.next() else {
        return;
    };
    let is_break = character == '\n' || (character == '\r' && characters.next() != Some('\n'));
    self.position.offset += character.len_utf8();
    if is_break {
        self.position.line += 1;
        self.position.column = 1;
    } else {
        self.position.column += 1;
    }
}
```

The others build on those:

- `skip_whitespace` moves past spaces, commas and `;` comments.
- `read_atom` reads one word, and `classify_token` decides whether it is a number, a keyword, a boolean or a symbol.
- `read_string` reads a string with its escapes.
- `read_collection` reads `( ... )`, `[ ... ]` or `{ ... }`.
- `read_form` looks at the first character and chooses one of the above:

```rust
/// Reads the form that starts with `character`, the current character. It
/// must not be whitespace or the start of a comment.
fn read_form(&mut self, character: char) -> Result<Node, Error> {
    if character == '"' {
        return self.read_string();
    }
    if let Some(collection) = Collection::from_opener(character) {
        if self.depth == MAX_DEPTH {
            return Err(self.error_here(ErrorKind::TooDeep { limit: MAX_DEPTH }));
        }
        self.depth += 1;
        let node = self.read_collection(collection);
        self.depth -= 1;
        return node;
    }
    if Collection::from_closer(character).is_some() {
        return Err(self.error_here(ErrorKind::UnexpectedCloser { character }));
    }
    if let Some(unsupported) = Unsupported::from_start(character) {
        return Err(self.error_here(ErrorKind::UnsupportedSyntax(unsupported)));
    }
    self.read_atom()
}
```

The reader **stops** at its first error. One missing bracket can make everything after it look wrong, so it is better to report it once.

A missing bracket is also hard to *place*: the list that lost its `)` takes the next one, and so on, until an outer list is left open. So `read_collection` also watches the indentation. A child on a new line that is not indented further than the line its parent starts on makes the parent a **suspect**. Suspects are only used if a bracket turns out to be missing, and the message then shows the first one as a guess.

**To skip at first:** the number checks at the end.

### `analyzer/mod.rs`: the entry point

```rust
/// Analyzes the forms the reader produced from `source`. Returns the model,
/// or every error in source order.
pub fn analyze(forms: &[Node], source: &str) -> Result<Model, Vec<Error>> {
    let mut analyzer = Analyzer::new(source);
    let mut model = analyzer.top_level(forms);
    for using in &mut model.usings {
        using.is_used = analyzer.libraries.contains_key(&using.library);
    }
    analyzer.check_libraries_are_declared(&model);
    if analyzer.errors.is_empty() {
        analyzer.check_references();
        analyzer.errors.extend(size_group::nested_widgets(&model));
    }

    let mut errors = analyzer.errors;
    if errors.is_empty() {
        Ok(model)
    } else {
        errors.sort_by_key(|error| error.span.start.offset);
        Err(errors)
    }
}
```

1. The **`Analyzer`** collects things as it walks the file: errors, the ids that were defined, the ids that were used, and the libraries the file needs.
2. **`top_level`**, in `analyzer/top_level.rs`, does the real walk.
3. **Two phases.** References ("this id does not exist") are only checked when there are no other errors. That avoids a pile of confusing follow-on errors from one mistake. Size groups are checked then too, because a group can come before its widgets.

Problems are written down with `report`:

```rust
fn report(&mut self, kind: ErrorKind, span: Span) {
    self.errors.push(Error { kind, span });
}
```

It returns nothing and stops nothing. That is what lets the analyzer carry on.

### `analyzer/object.rs`: the heart

`contents` is the loop over everything inside an object or a template:

```rust
fn contents(&mut self, args: &[Node], owner: Owner) -> Contents {
    let mut contents = Contents::default();
    let mut items = Items::new(args);
    while let Some(item) = items.next() {
        match &item.kind {
            NodeKind::Keyword(name) if name == "id" => {
                if let Some((id, span)) =
                    self.symbol_value(item, name, Expected::Symbol, &mut items)
                {
                    self.set_id(&mut contents.body.id, id, span);
                }
            }
            NodeKind::Keyword(name)
                if matches!(owner, Owner::Template(_)) && name == "extends" =>
            {
                if let Some((parent, span)) =
                    self.symbol_value(item, name, Expected::Type, &mut items)
                {
                    self.set_extends(&mut contents, parent, span, item);
                }
            }
            NodeKind::Keyword(name) => {
                if let Some(property) = self.property(owner, item, name, &mut items) {
                    self.add_property(&mut contents.body, property);
                }
            }
            NodeKind::List(list) => self.list_in_object(&mut contents.body, owner, item, list),
            NodeKind::Map(_) => self.report(ErrorKind::MapNotSupported, item.span),
            NodeKind::Symbol(name)
                if is_lowercase_name(name) && items.next_value().is_some() =>
            {
                let name = name.to_string();
                self.report(ErrorKind::PropertyWithoutColon { name }, item.span);
            }
            _ => self.unexpected(item, Place::Object, item.span),
        }
    }
    contents
}
```

- `owner` says whether this is an object, and of which type, or a template. Only a template has `:extends`, and only an `Adw.Breakpoint` has `(set ...)`.
- `items` is what is left to look at. `items.next()` takes one.
- A **keyword** is `:id`, or `:extends` in a template, or an ordinary property. Each of these also takes the value that follows it from `items`.
- A **list** can be many things: a child, a relation, a signal, a tag, a shorthand form. `list_in_object` decides which.
- A **name with a value after it**, like `spacing 6`, is a property that lost its colon. Both are taken, so there is only one error.
- **Anything else** is reported, and the loop goes on.

`set_id`, in `analyzer/ids.rs`, is a good small example of a rule:

```rust
pub(super) fn set_id(&mut self, slot: &mut Option<Id>, id: &str, span: Span) {
    if let Some(existing) = slot {
        self.report(
            ErrorKind::DuplicateProperty {
                name: "id".to_string(),
                first: existing.span,
                from: None,
                first_from: None,
            },
            span,
        );
    } else if id == TEMPLATE_ID || id == THIS_ID {
        let name = id.to_string();
        self.report(ErrorKind::ReservedId { name }, span);
    } else {
        self.define_id(id, span);
        *slot = Some(Id {
            name: id.to_string(),
            span,
        });
    }
}
```

"Already has an id: report a duplicate. The id is `template` or `this`: report that it is reserved. Otherwise: remember it and store it." The `slot` is the `id` of an object, a template or a menu, so all three follow the same rule.

### `analyzer/shorthand.rs`: a small, complete pattern

`margins` has a table that says, for each side, which options can set it, from the most specific to the most general:

```rust
/// Each side, with the options that set it from the most specific to the most
/// general.
const MARGIN_SIDES: [(&str, [&str; 3]); 4] = [
    ("margin-top", ["top", "block", "all"]),
    ("margin-bottom", ["bottom", "block", "all"]),
    ("margin-start", ["start", "inline", "all"]),
    ("margin-end", ["end", "inline", "all"]),
];
```

And the method that uses it:

```rust
/// `(margins :all 12 :top 24)` sets the margin properties. The more
/// specific option wins, whatever the order.
pub(super) fn margins(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
    let Some(options) = self.options(Form::Margins, args, &MARGIN_OPTIONS) else {
        return;
    };
    if options.is_empty() {
        self.report(ErrorKind::MalformedForm(Form::Margins), node.span);
    }
    for (property, deciding) in MARGIN_SIDES {
        let given = deciding.iter().find_map(|option| options.get(option));
        if let Some(option) = given
            && let Some(value) = Scalar::from_node(option.value)
        {
            self.add_property(
                body,
                Property {
                    name: property.to_string(),
                    value: Value::Text(Text::Scalar(value)),
                    from: Some(Form::Margins),
                    name_span: option.key.span,
                    span: option.key.span.to(option.value.span),
                },
            );
        }
    }
}
```

1. `self.options(...)` reads the `:keyword value` pairs and reports problems.
2. For each side, `find_map` picks the first option in the table that was given. For the top it tries `top`, then `block`, then `all`.
3. It adds an ordinary property, using the same `add_property` as a property you write yourself. So a clash between the two is found without any extra code.

Nothing after the analyzer knows that `margins` exists.

### `message.rs` and `render.rs`: sentences

`message.rs` has the words, and `render.rs` shows them in a terminal. They are apart because an editor shows the same words in its own way.

- `describe`, in `message.rs`, is one big `match` with a message for every error kind. A message is a title and a list of parts: text, or an excerpt of the source.
- `excerpt`, in `render.rs`, draws the source line and the carets. It copies tabs into the padding and counts characters the way the reader does, so the carets line up.
- `render_errors` handles several errors, with the "... and 3 more errors not shown" line.

One row of the table:

```rust
ErrorKind::DuplicateExtends { first } => Message::new("DUPLICATE EXTENDS")
    .text(format!(
        "This template already extends `{first}`, but I found another `:extends`:"
    ))
    .excerpt(span)
    .text("A template can only extend one type."),
```

---

## 6. Trying things out

- `cargo run -- --ast file.rsm` shows the tree and `cargo run -- --model file.rsm` shows the model. Most questions are answered by a three-line file and one of these.
- Put `dbg!(&something);` anywhere in the code to print a value with its file and line. It works in tests too. Remove it when you are done.
- `cargo doc --open` builds a browsable version of the comments in the code.
- `cargo check` finds mistakes without building the program, so it is the quickest thing to run after an edit.

---

## 7. How to read a test

The tests are **examples**. To learn what a function does, find its test. They live next to the code, in `reader/tests.rs`, `analyzer/tests.rs` and `render/tests.rs`. The command line is tested in `tests/cli.rs`.

Most of them are tables: a list of sources, and what should come out of each.

```rust
#[test]
fn a_keyword_without_a_value() {
    for (source, keyword) in [
        ("(Gtk.Box :spacing)", "spacing"),
        ("(Gtk.Box :b :c 1)", "b"),
        ("(Gtk.Box (tag x :b))", "b"),
        ("(Gtk.Box :id)", "id"),
        ("(Gtk.Box :id :b 1)", "id"),
        ("(Gtk.Box (margins :all))", "all"),
        ("(Gtk.Box (layout :column))", "column"),
        ("(Gtk.Box (accessibility :label))", "label"),
        ("(Gtk.Box (accessibility :labelled-by))", "labelled-by"),
        ("(menu :id)", "id"),
        ("(menu :id m (item :label))", "label"),
        ("(menu :id m (section :label))", "label"),
        ("(menu :id m (submenu :label :icon \"x\"))", "label"),
    ] {
        let error = error(source);
        let ErrorKind::MissingValue { keyword: found, .. } = error.kind else {
            panic!("{source}: {error:?}")
        };
        assert_eq!(found, keyword, "{source}");
    }
}
```

Read it as: "each of these sources has exactly one error, and it is a missing value for this keyword".

Some tests are **snapshots**: they compare a whole output with a saved copy, in a `snapshots/` folder. `every_message` does this for the wording of every error. If you change a message, the test fails and shows the difference. It is asking, "did you mean to change this?" If you did, accept it and look at the result:

```bash
INSTA_UPDATE=always cargo test
git diff
```

To run everything: `cargo test`. To run the tests whose name contains a word: `cargo test margins`.

---

## 8. Exercises

Do them on a scratch branch so nothing needs to stay.

1. **Look at your own file (5 minutes).** Run it with `--model` and find where each of your properties went. Then run it with `--ast` and compare.

2. **Change a message (10 minutes).** In `message.rs`, change the words of the `MissingValue` message. Run the tests and read the difference. Then accept the new snapshot, or revert.

3. **Add an alias (20 minutes).** Make `(margins :vertical 12)` mean the same as `:block`. You will touch `MARGIN_OPTIONS` and `MARGIN_SIDES`, and the compiler will tell you which numbers in their types to change. Then add a row to the `margins` test. What should happen if someone gives both `:block` and `:vertical`? Decide, and make a test say so.

4. **Trace an error from end to end (20 minutes).** `(using Gtk 3.0)` is an error, because Rasma is for GTK 4. The only version accepted is `4.0`: it names the version of the GIR metadata, not the GTK release you have installed, so `4.10` is wrong too. Start from the `UnsupportedGtkVersion` variant in `error.rs` and find where it is reported, where it becomes a sentence, and which tests cover it. In `add_using`, why is the library kept even when its version is wrong? Move the `push` into an `else`, run the tests, and see. Then revert.

When you are stuck, ask "what is the smallest input that shows this?" and put it in a file.

---

## 9. Known gaps

| Gap | Status |
|---|---|
| `:inverted` in a `bind` is accepted for properties that are not booleans | Open: needs the types from the GIR files |
| A misspelt property or signal of a template itself is accepted, because it could be one of the application | Open: needs a way to declare them |
| The properties in `layout` are not checked | Open: they depend on the parent |

---

## 10. Words used in this project

- **Form:** one piece of Rasma syntax: a word, a number, a string, or a bracketed group.
- **AST** ("abstract syntax tree"): the tree of forms the reader produces, with no GTK meaning yet.
- **Node:** one item in that tree.
- **Span:** where something starts and ends in the source.
- **Model:** what the analyzer builds: objects, properties, menus.
- **Stage:** one step of the pipeline: read, analyze, check, lint, then emit.
- **Shorthand:** a form that stands for ordinary properties or tags.
- **Variant:** one of the possibilities of an enum.
- **Snapshot test:** a test that compares a whole output with a saved copy.
- **Crate:** a Rust package. Rasma is one, and it uses `clap` for the command line, `quick-xml` to read GIR files and `insta` for snapshots.
