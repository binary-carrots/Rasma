# Rasma Syntax Reference

Rasma is a declarative language for describing GTK interfaces. It is inspired by EDN and Clojure syntax and compiles to standard GtkBuilder `.ui` XML.

This document describes the language. Everything in it works, except for the ideas in section 17.

## 1. Basic structure

Rasma uses parentheses to describe forms and GTK objects.

```clojure
(Gtk.Label
  :label "Hello, world!")
```

A GTK object consists of its type name, followed by property assignments, direct child objects and, where supported, named child relations.

```clojure
(Gtk.Box
  :orientation vertical
  :spacing 12

  (Gtk.Label
    :label "Hello")

  (Gtk.Button
    :label "Continue"))
```

## 2. Data types and collections

Rasma uses a small set of familiar data types.

| Syntax | Meaning |
|---|---|
| `(...)` | Lists and language forms |
| `[...]` | Ordered vectors |
| `{...}` | Maps |
| `:keyword` | Keywords: property names, option names, attribute names and map keys |
| `symbol` | Identifiers, type names, enum values and other symbolic values |
| `"text"` | Strings |
| `42` | Integers |
| `3.14` | Floating-point numbers |
| `true`, `false` | Booleans |

Commas are treated as whitespace.

Keywords name things: a property, an option of a form, an attribute, or a map key. They are never used as values. Values are strings, numbers, booleans and symbols.

`nil` is reserved, and an error wherever a value is needed. A property without a value is simply left out, and `unset` (section 11) clears one while a breakpoint applies.

### Vectors

Vectors represent ordered collections of plain values: strings, numbers, booleans and symbols.

For example, the CSS classes of a widget are a vector of strings:

```clojure
(Gtk.Label
  :label "Permissions"
  :css-classes ["title-1" "dim-label"])
```

The `:css-classes` property sets the whole list. See `styles` in section 11 for adding classes instead.

The strings of a `Gtk.StringList` are another example:

```clojure
(Gtk.StringList
  :strings [
    "Umask"
    "Files"
    "Directories"])
```

Anything else inside a vector is an error, such as an object, a `bind` or another vector. A vector becomes the text of one property, with one value per line. That is also why a translatable string is an error there: GTK cannot translate the lines one by one. A line break inside a string starts a new value.

### Maps

Maps represent key/value associations.

```clojure
{:name "Permissions"
 :enabled true
 :count 3}
```

Map entries are preserved in source order in the AST. A map must contain an even number of forms, because keys and values alternate.

No form uses maps at the moment, so the analyzer reports every map as an error. They are kept available for future features (see section 17).

Maps are not used to represent GTK enum values. Enum values are symbols:

```clojure
(Gtk.Box
  :orientation vertical)
```

### Lexical rules

These rules describe how the reader turns text into values.

**Whitespace and comments.** Spaces, tabs, line breaks and commas separate forms. A `;` starts a comment that runs to the end of the line.

**Strings.** A string starts and ends with `"` and may contain any Unicode text. The escapes `\"`, `\\`, `\n` and `\t` are recognized, and any other escape is an error. A string cannot contain a raw line break. A string that is not closed on the same line is an error, reported at its opening quote.

**Integers and floats.** Integers are signed 64-bit values, and an integer outside that range is an error. Floats may have a fractional part, an exponent, or both (`1.5`, `1e5`, `2.5e-3`). A float that overflows to infinity, or a non-zero float that rounds to zero, is an error.

**Keywords.** A keyword is a single `:` followed by a name. The name starts with an ASCII letter and continues with ASCII letters, digits, `-` and `_`. A second colon, a dot or any other character is an error.

**Symbols.** Any other word is a symbol. Symbols may contain dots (`Gtk.Label`), slashes (`4/3`) and other characters, but cannot start with `#`, `\`, `^` or `'`.

**Brackets.** A name right before a `(` is an error, because other languages call functions like that: write `(_ "Hello")`, and not `_("Hello")`.

**Nesting.** At most 128 brackets can be open at once.

**Unsupported syntax.** Sets (`#{}`), tagged literals, discard forms (`#_`), character literals, metadata (`^`) and quoting (`'`) are not part of the language. The reader reports them as errors.

## 3. Properties and children

Rasma distinguishes between three ways of describing the contents of a GTK object:

1. Property assignments.
2. Direct child objects.
3. Named child relations.

These correspond to different GtkBuilder concepts and must not be conflated.

### Properties

Properties use keyword/value pairs:

```clojure
(Gtk.Window
  :title "Example"
  :default-width 600
  :default-height 400)
```

Every property keyword is followed by exactly one value.

A property can also contain another object:

```clojure
(Adw.ToolbarView
  :content
    (Adw.PreferencesPage))
```

Here, `:content` is a GObject property. The nested object is its value.

### Direct children

A nested GTK object can also represent a direct child:

```clojure
(Gtk.Window
  :title "Example"
  :default-width 600
  :default-height 400

  (Gtk.Box
    :orientation vertical

    (Gtk.Label
      :label "Hello")))
```

The nested `Gtk.Box` is the window's child.

There is no need to write `:child` explicitly. Rasma uses direct nesting to represent the default child relationship.

### Named child relations

Some widgets support additional, specifically named child relationships.

Rasma represents these with a list whose first element is the relation name:

```clojure
(:relation-name
  (Child.Widget))
```

For example, `Adw.ToolbarView` supports a `top` child relation:

```clojure
(Adw.ToolbarView
  (:top
    (Adw.HeaderBar
      :show-title true))

  :content
    (Adw.PreferencesPage))
```

This corresponds to the following GtkBuilder structure:

```xml
<object class="AdwToolbarView">
  <child type="top">
    <object class="AdwHeaderBar"/>
  </child>
  <property name="content">
    <object class="AdwPreferencesPage"/>
  </property>
</object>
```

Notice the distinction:

- `(:top ...)` becomes a named `<child type="top">` relation.
- `:content ...` becomes a `<property name="content">` assignment.

The relation name identifies a child relationship supported by the parent widget. It is not a GObject property and is not a special Rasma construct for a particular widget.

Rasma uses generic relation syntax. The analyzer will eventually validate relation names against the actual widget and its supported GtkBuilder child relationships.

### Summary

| Rasma syntax | GtkBuilder concept |
|---|---|
| `:property value` | `<property>` |
| `(Child.Widget ...)` | Default `<child>` |
| `(:relation-name (Child.Widget ...))` | Named `<child type="...">` |

## 4. Library declarations

Libraries and namespaces are declared with `using`.

```clojure
(using Gtk 4.0)
(using Adw 1)
```

These declarations identify the libraries and versions used by the interface.

A file that contains objects, a template or a menu must declare GTK with `(using Gtk 4.0)`. Any other library must be declared the same way before its types are used. The order of the `using` forms does not matter, but they are conventionally written at the top of the file.

## 5. Type names

Every object names its type. There are two kinds of type name, and the spelling tells them apart.

**Library types** are written `Namespace.Class`, like `Gtk.Label` or `Adw.HeaderBar`. The namespace must have been declared with `using`. The type is checked against the GIR metadata of that library (see section 16).

**Application types** are written `app.Name`, where `Name` is the type name exactly as the application registers it with GTK:

```clojure
(app.ConcessioPermissions
  :id permissions)
```

Rasma does not convert or check the name. It emits `Name` unchanged, without `app.`, as the `class` attribute in the GtkBuilder XML. Registering the type with GObject is the responsibility of the application or its language binding, not of Rasma.

No other spelling is allowed. A bare name such as `Box` is an error, because it could be a library type with a forgotten namespace or a misspelled application type. The error message suggests both spellings.

Only the part before the dot tells the two apart. `app` always stands for the application, so no library can be declared with that name.

Rasma has no metadata for an application type, so the analyzer cannot check the properties used on it. GTK checks them when the interface is loaded.

The same spellings are used wherever a type is named, including the `:extends` value of a template. A template's own name is written plainly, as described in section 7.

## 6. Callbacks

A callback is the name of a function supplied by the application. Callbacks are used in `on` forms (see section 8), and nowhere else:

```clojure
(on clicked save_file)
```

Nothing needs to be declared. The position in the `on` form already says that the name belongs to the application.

The name is written exactly as the application registers it with GTK. Rasma does not convert it and does not check its style or its existence, so `save_file` and `saveFile` are equally valid. Using the correct name is the responsibility of the application.

## 7. Templates

A template describes a GTK widget hierarchy associated with a custom application class.

```clojure
(template MainWindow
  :extends Adw.ApplicationWindow

  :title "Example"
  :default-width 600
  :default-height 400

  (Adw.ToolbarView
    (:top
      (Adw.HeaderBar))

    :content
      (Gtk.Box
        :orientation vertical
        :spacing 12

        (Gtk.Label
          :label "Hello, world!"))))
```

The `:extends` declaration identifies the parent GTK type.

A template can contain properties, direct children, named child relations and signal declarations.

A template's name is written plainly. A name on its own, like `MainWindow`, is the application-defined type that the template describes, and it is not written with `app.` because the template is its definition. The `:extends` value uses the type spellings of section 5.

A dotted name, like `Gtk.ListItem`, names an existing library type instead. This is how the templates of list items are written, described below.

A file contains at most one top-level template. GTK loads a template by its type, so a second template in the same file would not be loaded. A file may also contain no template, for an interface that is built from plain objects. Plain objects may sit next to a template in the same file, and they share its ids.

### Templates of list items

A widget such as `Gtk.ListView` makes its rows with a factory. A `Gtk.BuilderListItemFactory` holds a template that describes one row:

```clojure
(Gtk.ListView
  :model selection
  :factory
    (Gtk.BuilderListItemFactory
      (template Gtk.ListItem
        :child
          (Gtk.Label
            :label (bind (lookup template :item :as app.Song :title))))))
```

The `item` property of the `template` is the object the row shows. Section 9 describes `lookup`.

The template has one of these types:

| Type | Makes | Used by |
|---|---|---|
| `Gtk.ListItem` | a row or a grid cell | `:factory`, and `:list-factory` of a `Gtk.DropDown` |
| `Gtk.ListHeader` | the header of a section | `:header-factory` |
| `Gtk.ColumnViewCell` | a cell of a column | `:factory` of a `Gtk.ColumnViewColumn` |
| `Gtk.ColumnViewRow` | a whole row of a column view | `:row-factory` |

These types are not widgets, so nothing can be nested directly in them. The widget they show is the value of `:child`. A `Gtk.ColumnViewRow` has no `:child`, only properties such as `:activatable`.

GtkBuilder treats such a template as a separate document, embedded as text. It has its own ids, so it cannot use an id of the file around it, and the file cannot use an id of the template. A factory holds one template, and a template can only be written at the top level of a file or directly inside a `Gtk.BuilderListItemFactory`.

## 8. Signals

Signals are connected using the `on` form:

```clojure
(on signal-name callback_name)
```

For example:

```clojure
(template MainWindow
  :extends Adw.ApplicationWindow

  (Gtk.Button
    :label "Save")

  (on close-request window_close_request))
```

The first argument is the signal name, which belongs to GTK. The second is the callback name, which belongs to the application (see section 6).

Rasma does not use Blueprint-style `$` markers for callback references. Callbacks need no marker, because only the application can provide them.

### Signal options

Options follow the two positional arguments as keyword/value pairs. They correspond to attributes of the GtkBuilder `<signal>` element:

```clojure
(on clicked save_file :after true)
(on clicked save_file :swapped true :object other-widget)
```

| Option | Value | GtkBuilder attribute |
|---|---|---|
| `:after` | boolean | `after` |
| `:swapped` | boolean | `swapped` |
| `:object` | symbol (the `:id` of an object) | `object` |

## 9. Bindings

The `bind` form represents a property binding. The value of a property is kept in sync with a property of another object.

```clojure
(Gtk.Label
  :label (bind template :username))
```

There are two kinds of binding, and the shape shows which one it is:

| Shape | Reads | Options |
|---|---|---|
| `(bind source :property ...)` | one property of the source | yes |
| `(bind (lookup ...))`, or another expression | a value any number of steps away | no |

Use the first one whenever one property is enough. The second one is described under "Lookups", "Fallbacks" and "Closures" below. GtkBuilder has these same two kinds, a `<property>` with a `bind-source` and a `<binding>`, and only the first has flags.

The source of the first kind is one of two things.

**`template`** is the instance of the template being defined. It is not an object id in the file. Its properties are the GObject properties of the custom widget class, including the properties it inherits from its parent type. The properties that the application adds to its own class must be declared and implemented by the application. Rasma and GtkBuilder do not create them.

`template` can only be used inside a `(template ...)`, and no object can use `template` as its `:id`.

**An object id** is the `:id` of another object in the same document:

```clojure
(Gtk.Box
  (Gtk.Entry :id search-entry)

  (Gtk.Label
    :label (bind search-entry :text)))
```

An id may be used before the object it names is written. GtkBuilder allows such forward references.

The analyzer checks that the source exists. It checks the property name when it has metadata for the source type: GTK and libadwaita types, and the inherited properties of a template. Properties that an application-defined type adds cannot be checked, which is the same rule as for any other property of such a type (see section 16).

### Binding options

Options follow the property as keyword/value pairs. They correspond to the `bind-flags` attribute of the GtkBuilder `<property>` element:

```clojure
(Gtk.Switch
  :active (bind template :dark-mode :bidirectional true))
```

| Option | Value | Default | GtkBuilder flag | Meaning |
|---|---|---|---|---|
| `:sync-create` | boolean | `true` | `sync-create` | Copy the value when the interface is loaded, not only when the source changes |
| `:inverted` | boolean | `false` | `invert-boolean` | Copy the opposite of the value. Both properties must be booleans |
| `:bidirectional` | boolean | `false` | `bidirectional` | Changes to this property are also copied back to the source |

The options are independent and can be combined freely.

GtkBuilder itself does not copy the value on loading unless `sync-create` is given, so the property would keep its own value until the source first changes. That is rarely what is wanted, so Rasma turns it on by default, as Blueprint does. `:sync-create false` turns it off.

The analyzer can only check that `:inverted` is used on booleans when it has metadata for the types.

### Lookups

A `lookup` reads through several objects, one property after another. This shows the title of the selected song in a list:

```clojure
(Gtk.Label
  :label (bind (lookup selection :selected-item :as app.Song :title)))
```

It reads from left to right: start at `selection`, take its `selected-item`, which is an `app.Song`, and take the `title` of that.

A lookup is written `(lookup start step ...)`:

- The **start** is an object id, `template` inside a template, `this` (described below), or another expression.
- Each **`:property`** reads that property of what the steps before it lead to. There is at least one, and there can be any number.
- **`:as Type`** says what type the steps before it lead to. The type is written like any other (see section 5). It always comes before the property that needs it.

`:as` is the only keyword with a value. Every other keyword is a property.

```clojure
(lookup selection
  :selected-item :as app.Person
  :address :as app.Address
  :city)
```

GTK knows the type of an object with an id, and of most properties, so most steps need no `:as`. It is needed after a property that can hold any object, such as `selected-item` of a selection or `item` of a list item. Without it, a property that the declared type does not have is an error.

The value is kept in sync in one direction, and it is also set when the interface is loaded. If a step has no value, for example because nothing is selected, the property keeps the value it had. A `try` can give it another one, as described below.

A property is never written with a dot, as in `selection.selected-item`. Dots only appear in the names of types.

In GtkBuilder each property is a `<lookup>` element around the one before it, and `:as` is the `type` of the element that follows it:

```xml
<binding name="label">
  <lookup name="title" type="Song">
    <lookup name="selected-item">selection</lookup>
  </lookup>
</binding>
```

### `this`

`this` is the object an expression is evaluated for. Inside a `bind` that is the object the property belongs to, so a label can show the title of its own window without any ids:

```clojure
(Gtk.Label
  :label (bind (lookup this :as Gtk.Label :root :as Gtk.Window :title)))
```

`this` can only be the start of a lookup, and it must be followed by `:as`, because GTK cannot know its type and stops the application when it is missing. No object can use `this` as its `:id`.

### Fallbacks

A `try` holds two or more expressions, and its value is that of the first one that has a value. Without it, a label that shows the selected contact keeps showing the old one when nothing is selected:

```clojure
(Gtk.Label
  :label (bind (try (lookup selection :selected-item :as app.Contact :email)
                    (_ "Nobody selected"))))
```

Each argument is an expression or a fixed value: a string, a number, a boolean or a translatable string. A symbol is an error, because in an expression it would be the id of an object. A whole number has to fit in 32 bits. A fixed value always has a value, so it is written last.

All of them need the same type as the first one. Otherwise GTK prints a warning and never sets the property, for example when the first is a text and the last is `5`. The analyzer cannot check this yet.

`try` needs GTK 4.22 or later, where GtkBuilder added the `<try>` element. An older version reports an error when the interface is loaded. `(using Gtk 4.0)` names the version of the API and does not check this.

A `try` can be used wherever a `lookup` can, including as the start of a lookup.

### Closures

A `closure` calls a function of the application, to turn values into another one:

```clojure
(Gtk.Label
  :label (bind (closure format_size (lookup file :size) :returns string)))
```

It is written `(closure function argument ... :returns Type)`:

- The **function** is named like the callback of a signal (see section 8). The application provides it.
- The **arguments** are the same as those of a `try`: expressions and fixed values. There can be none.
- **`:returns`** is the type of the result, and it is required, because GTK cannot know it. It is `string`, `int`, `bool` or `double`, or a class like `Gtk.StringObject` or `app.Song`.

GTK calls the function with one more value at each end: first the object the expression is evaluated for, which is `this`, and last the template. The first is null while that object is being freed. So this is the C function for the example above, in a template called `MainWindow`:

```c
char *format_size (GObject *this, guint64 size, MainWindow *window);
```

In Vala, a method needs `[CCode (instance_pos = -1)]` and a first parameter for `this`:

```vala
[GtkCallback]
[CCode (instance_pos = -1)]
private string format_size (Object? widget, uint64 size) { ... }
```

GTK calls the function again only when one of its arguments changes. So the result should depend on nothing but the arguments.

In GtkBuilder this is a `<closure>` element, and Rasma translates the basic types to the names GTK uses, such as `gchararray` for `string`.

### Expressions as values

Some properties hold an expression itself instead of its value. GTK evaluates it when it needs to, for example for every item of a list. Such a property takes an expression without a `bind`, and `this` is the item:

```clojure
(Gtk.DropDown
  :enable-search true
  :expression (lookup this :as app.Language :name))
```

This is emitted as a `<property>` that contains the `<lookup>`. In GTK and libadwaita, every property that holds an expression is called `expression`, as in `Gtk.DropDown`, `Gtk.StringFilter` and `Adw.ComboRow`. The analyzer reports an expression without a `bind` in any other property of their types, because the `bind` was probably forgotten. It allows one in any property of an application type or a template, whose properties it does not know.

A `lookup`, `try` or `closure` can only be used inside a `bind` form or another expression, or as the value of such a property.

## 10. Custom tags

Some GTK classes accept extra XML elements in their GtkBuilder definition. These custom tags cover what plain properties cannot express, such as the condition and the setters of an `Adw.Breakpoint`. Rasma writes them with the `tag` form, which mirrors an XML element one to one:

```clojure
(Adw.Breakpoint
  :id breakpoint
  (tag condition "max-width: 500sp")
  (tag setter :object breakpoint_bin :property child label_narrow))
```

This corresponds to:

```xml
<object class="AdwBreakpoint" id="breakpoint">
  <condition>max-width: 500sp</condition>
  <setter object="breakpoint_bin" property="child">label_narrow</setter>
</object>
```

The rules:

- The first argument is the name of the element, made of letters, digits, `-` and `_`.
- Keyword/value pairs are the attributes of the element. An attribute value is a string, a number, a boolean or a symbol.
- Every other form is content, in order: strings, numbers, booleans, symbols, translatable strings such as `(_ "text")`, and nested `(tag ...)` forms.
- Attributes and content may be written in any order. Attributes first reads like XML, and it is the order used in this document.
- A `tag` is only valid directly inside an object or a template.

Rasma does not know which tags a class supports. It checks the shape of a tag and not its meaning, so GTK reports an unknown tag when the interface is loaded. The shorthand forms of section 11 cover the most common tags.

### File filters

Some extra elements also exist as ordinary properties, and then a `tag` is not needed. The rules of a `Gtk.FileFilter` are vectors of strings:

```clojure
(Gtk.FileFilter
  :name (_ "Images")
  :mime-types ["image/*"]
  :patterns ["*.svg.gz"]
  :suffixes ["png" "jpg"])
```

A file matches when at least one rule does. `:suffixes` ignores case, so `"png"` also matches `PHOTO.PNG`, and it is usually better than a pattern like `"*.png"`.

These properties need GTK 4.10. The same filter for older versions is written with tags:

```clojure
(Gtk.FileFilter
  :name (_ "Images")
  (tag mime-types
    (tag mime-type "image/*"))
  (tag patterns
    (tag pattern "*.svg.gz"))
  (tag suffixes
    (tag suffix "png")
    (tag suffix "jpg")))
```

The `<suffixes>` element needs GTK 4.4. Before that, only MIME types and patterns are available.

## 11. Shorthand forms

A shorthand form is written inside an object or a template and expands into the properties and tags described in the sections above. Shorthand makes common patterns shorter. It adds no capability, because everything it does can also be written in full.

Some of them belong to one class, like `strings` to `Gtk.StringList`. Those can be used in an object of that class, and in a template that extends it.

A shorthand form is not valid anywhere else. An error in one points at the form as it was written, and a property that a shorthand form produced is reported with the name of the form it came from.

Forms for one class, like `mark` for a `Gtk.Scale`, are not accepted on an application type, because Rasma cannot know what it extends. They do work in the template of such a type, as in `(template MyScale :extends Gtk.Scale (mark 0))`.

`layout`, `accessibility` and `styles` can only be used in a widget, because GTK does not load a file that has them in anything else.

### margins

```clojure
(margins :all 12)
(margins :inline 8 :block 4)
(margins :top 1 :bottom 2 :start 3 :end 4)
```

`margins` sets the margin properties of a widget:

| Option | Sets |
|---|---|
| `:all` | `margin-top`, `margin-bottom`, `margin-start` and `margin-end` |
| `:inline` | `margin-start` and `margin-end` |
| `:block` | `margin-top` and `margin-bottom` |
| `:top` | `margin-top` |
| `:bottom` | `margin-bottom` |
| `:start` | `margin-start` |
| `:end` | `margin-end` |

Values are integers. Inside one form the more specific option wins: a side overrides `:inline` and `:block`, which override `:all`. So `(margins :all 12 :top 24)` sets the top margin to 24 and the others to 12, whatever the order of the options. Naming the same option twice is an error.

Writing a margin property such as `:margin-top` in the same object as a `margins` form that sets the same side is a duplicate property, like any other.

`:start` and `:end` follow the text direction, so they suit right-to-left languages. `:inline` and `:block` are named after the CSS logical properties.

### layout

```clojure
(Gtk.Grid
  (Gtk.Button (layout :column 0 :row 0))
  (Gtk.Button (layout :column 0 :row 1 :row-span 2)))
```

`layout` says how a widget is placed in its parent. It is written inside the widget and not the parent, and takes keyword/value pairs. Each value is a string, a number, a boolean, a symbol or a translatable string. `(layout :column 0 :row 1)` expands to `(tag layout (tag property :name column 0) (tag property :name row 1))`.

The names that can be used depend on the parent:

| Parent | Names |
|---|---|
| `Gtk.Grid` | `:column`, `:row`, `:column-span` and `:row-span` |
| `Gtk.Overlay` | `:measure` and `:clip-overlay` |
| `Gtk.Fixed` | `:transform` |

Naming the same one twice is an error. The analyzer does not check that the parent knows a name. GTK warns about an unknown one when the interface is loaded, and ignores it.

### accessibility

```clojure
(Gtk.Button
  :icon-name "folder-download-symbolic"
  (accessibility :label (_ "Download") :described-by size-label))
```

`accessibility` describes a widget to screen readers and other assistive tools. It takes keyword/value pairs, and naming the same one twice is an error. The names are GTK's own, and are called properties, relations and states there:

| Group | Names |
|---|---|
| [Properties](https://docs.gtk.org/gtk4/enum.AccessibleProperty.html) | `:autocomplete`, `:description`, `:has-popup`, `:help-text`, `:key-shortcuts`, `:label`, `:level`, `:modal`, `:multi-line`, `:multi-selectable`, `:orientation`, `:placeholder`, `:read-only`, `:required`, `:role-description`, `:sort`, `:value-max`, `:value-min`, `:value-now`, `:value-text` |
| [Relations](https://docs.gtk.org/gtk4/enum.AccessibleRelation.html) to a widget | `:active-descendant`, `:controlled-by`, `:controls`, `:described-by`, `:description-for`, `:details`, `:details-for`, `:error-message`, `:error-message-for`, `:flow-from`, `:flow-to`, `:label-for`, `:labelled-by`, `:owns` |
| Relations that hold a number or a text | `:col-count`, `:col-index`, `:col-index-text`, `:col-span`, `:pos-in-set`, `:row-count`, `:row-index`, `:row-index-text`, `:row-span`, `:set-size` |
| [States](https://docs.gtk.org/gtk4/enum.AccessibleState.html) | `:busy`, `:checked`, `:disabled`, `:expanded`, `:hidden`, `:invalid`, `:pressed`, `:selected`, `:visited` |

The source does not say which group a name is in, because no name is in two. The example expands to `(tag accessibility (tag property :name label (_ "Download")) (tag relation :name described-by size-label))`. An unknown name is an error, and the closest one is suggested.

`:help-text` needs GTK 4.16. `:label-for`, `:description-for`, `:controlled-by`, `:details-for`, `:error-message-for` and `:flow-from` need GTK 4.18.

A relation to a widget takes one id, which must exist in the file. GTK allows more than one for some relations, but only in code: from a file it keeps the last one and drops the rest. So a list such as `:labelled-by [title subtitle]` is an error.

Every other value is a string, a number, a boolean, a symbol or a translatable string. The analyzer does not check which of these a name needs. GTK warns about a wrong one when the interface is loaded.

### styles

```clojure
(styles "suggested-action" "pill")
```

`styles` adds CSS classes to a widget. It takes the names of the classes as strings and expands to `(tag style (tag class :name "suggested-action") (tag class :name "pill"))`. The `<style>` element adds the classes and keeps the ones the widget sets for itself. The `:css-classes` property sets the whole list and replaces them. Use `:css-classes` for exactly these classes, and `styles` for also these.

### strings

```clojure
(Gtk.StringList
  (strings "Violin" "Guitar" (_ "Harp")))
```

`strings` fills a `Gtk.StringList`. It takes strings and translatable strings, and expands to `(tag items (tag item "Violin") (tag item "Guitar") (tag item (_ "Harp")))`.

The class also has a `:strings` property, which takes a vector: `:strings ["Violin" "Guitar"]`. It needs GTK 4.10 and its strings cannot be translated. The `strings` form works in every version of GTK 4, and is the one to use for text that people read.

`strings` can only be used directly inside a `Gtk.StringList`.

### widgets

```clojure
(Gtk.SizeGroup
  :mode horizontal
  (widgets button1 button2))
```

`widgets` lists the widgets of a `Gtk.SizeGroup`, which gives them all the same size. It takes the ids of widgets in the same file, and expands to `(tag widgets (tag widget :name button1) (tag widget :name button2))`.

`widgets` can only be used directly inside a `Gtk.SizeGroup`.

The analyzer checks that each id exists, and suggests the closest one when it does not. Listing the same widget twice is an error.

Listing a widget together with something inside it is an error too, because GTK crashes on that. The content of a popover does not count as inside the widgets around it. The analyzer does not look inside a `Gtk.ScrolledWindow`, where it depends on the properties of the scrolled window, and does not see a widget that is placed by its id, as in `:child button`.

The analyzer does not check that the id belongs to a widget.

### offsets

```clojure
(Gtk.LevelBar
  (offsets :low 0.3 :almost-full 0.9))
```

`offsets` names the levels of a `Gtk.LevelBar`, so that CSS can style each one. It takes names with numbers, and expands to `(tag offsets (tag offset :name low :value 0.3) (tag offset :name almost-full :value 0.9))`.

Each number is the top of its level. The filled part of the bar gets the name of the lowest offset that is not below the value, as a CSS class.

GTK starts with `low` at 0.25, `high` at 0.75 and `full` at 1, and using one of these names moves it. They stay where they are when `:max-value` changes. On a bar that goes to 10, set all three, or a value of 1 counts as `full`.

A negative number is an error, and so is the same name twice. The analyzer does not compare the numbers with `:min-value` and `:max-value`. GTK ignores an offset outside of them, with a warning.

`offsets` can only be used directly inside a `Gtk.LevelBar`.

### mark

```clojure
(Gtk.Scale
  :draw-value false
  (mark -1)
  (mark 0 (_ "Origin") :position top)
  (mark 1))
```

`mark` adds a mark to a `Gtk.Scale`. It takes a number, a label and options. The label is a string or a translatable string, and can be left out.

| Option | Value |
|---|---|
| `:position` | `top`, `bottom`, `left` or `right`. A mark is at the bottom unless this says otherwise. |

On a vertical scale, `top` is the left side and `bottom` is the right side. `left` means the same as `top`, and `right` the same as `bottom`, whatever the orientation.

The label is Pango markup, so `"<b>0</b>"` is bold, and `&` has to be written as `&amp;`.

All the marks of a scale expand to one tag: `(tag marks (tag mark :value -1) (tag mark :value 0 :position top (_ "Origin")) (tag mark :value 1))`.

`mark` can only be used directly inside a `Gtk.Scale`.

### response

```clojure
(Adw.AlertDialog
  :heading (_ "Delete the song?")
  :default-response cancel
  :close-response cancel
  (response cancel (_ "Cancel"))
  (response delete (_ "Delete") :appearance destructive))
```

`response` adds a button to an `Adw.AlertDialog`. It takes a name, a label and options. The application uses the name to know which button was clicked, and `:default-response` and `:close-response` refer to it. It only has to be unique in its dialog, and is separate from the ids of objects. The label is a string or a translatable string.

| Option | Value |
|---|---|
| `:appearance` | `default`, `suggested` or `destructive` |
| `:enabled` | `true` or `false`. A button is enabled unless this says otherwise. |

The buttons keep the order they are written in. All of them expand to one tag: `(tag responses (tag response :id cancel (_ "Cancel")) (tag response :id delete :appearance destructive (_ "Delete")))`.

`response` can also be used in an `Adw.MessageDialog`, which is deprecated since libadwaita 1.6, and nowhere else. The analyzer does not check that `:default-response` and `:close-response` name a button, because an application can add buttons in code.

### condition

```clojure
(Adw.Breakpoint
  (condition :max-width 500sp)
  (set sidebar :visible false))
```

`condition` says when an `Adw.Breakpoint` applies. It holds one test, and expands to `(tag condition "max-width: 500sp")`.

| Test | Value |
|---|---|
| `:min-width`, `:max-width`, `:min-height`, `:max-height` | A number with the unit `sp`, `px` or `pt`. Without a unit it is in pixels. |
| `:min-aspect-ratio`, `:max-aspect-ratio` | The width and the height as whole numbers, like `4/3`, or one whole number. |

`sp` grows with the text size the user chose, so it is usually the best unit.

`and` and `or` combine two or more tests. With `and` all of them must hold, and with `or` one is enough:

```clojure
(condition (and :min-width 400sp :max-width 800sp))

(condition (or :max-width 400sp :max-height 300sp))

(condition (or :max-width 400sp
               (and :max-height 300sp :min-width 600sp)))
```

Tests side by side without `and` or `or` are an error, and so is the same test twice in one group.

`condition` can only be used directly inside an `Adw.Breakpoint`, and only once. `and` and `or` can only be used inside a `condition`. The class has a property called `condition`, but GTK cannot read it from a file, so `:condition` on an `Adw.Breakpoint` is an error.

### set

```clojure
(Adw.Breakpoint
  (condition :max-width 500sp)
  (set box :orientation vertical :spacing 6)
  (set sidebar :visible false))
```

`set` lists the properties of one object that an `Adw.Breakpoint` changes while its condition holds. The first argument is the id of an object in the same file, and the keyword/value pairs after it are its properties. Each value is a string, a number, a boolean, a symbol or a translatable string `(_ "text")`. Each pair expands to one tag, `(tag setter :object id :property property value)`.

`set` can only be used directly inside an `Adw.Breakpoint`, because no other class has setters.

The analyzer checks that the id exists, and suggests the closest one when it does not. GTK reports a setter in an object that does not accept it when the interface is loaded.

### unset

```clojure
(Adw.Breakpoint
  (condition :max-width 500sp)
  (unset button :child :tooltip-text))
```

`unset` clears properties of one object while the condition of an `Adw.Breakpoint` holds. It takes the id of an object in the same file and the names of its properties, without values. A property that holds an object becomes empty, and a text becomes the empty text. Each name expands to one tag without content, `(tag setter :object button :property child)`.

Numbers, booleans and enum values cannot be cleared, so give them a value with `set`. GTK warns when an `unset` names one of these, and leaves it as it was.

`unset` can only be used directly inside an `Adw.Breakpoint`.

## 12. Menus

The `menu` form defines a menu model. It can be written at the top level of a file:

```clojure
(menu :id primary-menu
  (section
    (item :label (_ "Preferences")
          :action "app.preferences")

    (item :label (_ "Keyboard Shortcuts")
          :action "win.show-help-overlay"))

  (section
    (item :label (_ "About")
          :action "app.about"
          :icon "help-about-symbolic")))
```

It corresponds to the `<menu>` element of GtkBuilder. The `:id` is what other objects use to refer to it, for example `:menu-model primary-menu`, so a menu at the top level must have one. A file that contains a menu declares GTK like any file with objects.

A menu can also be written where it is used, as the value of a property. It then needs no id, but may have one if something else uses it too:

```clojure
(Gtk.MenuButton
  :icon-name "open-menu-symbolic"
  :menu-model
    (menu
      (item :label (_ "About") :action "app.about")))
```

This is a `<menu>` element inside the `<property>` element, which GtkBuilder accepts with or without an id.

The value of `:menu-model` and `:extra-menu`, when it is a symbol, is the id of a menu. The analyzer checks that the id exists. The object it names does not have to be a `menu` form, because an application can have menu types of its own.

A menu contains items, sections and submenus:

- An **item**, `(item ...)`, has only attributes, written as keyword/value pairs. Values are strings, numbers, booleans, symbols or translatable strings.
- A **section**, `(section ...)`, groups items. A **submenu**, `(submenu ...)`, is a menu that opens from an item. Both may have attributes of their own, written before their contents, and both may contain items, sections and submenus:

```clojure
(submenu :label (_ "Sort")
  (item :label (_ "By Name") :action "win.sort")
  (item :label (_ "By Date") :action "win.sort"))
```

Attribute names are the names GTK gives menu attributes, for example `:label`, `:action`, `:target`, `:icon`, `:use-markup` and `:verb-icon` on items, `:display-hint` on sections and `:icon` on submenus. Rasma does not restrict them, because menu attributes are open-ended.

Translatable labels use `(_ "text" :context "..." :comments "...")`, as everywhere else. `:target` is an action target, described below.

### Action targets

Several buttons or menu items can share one action, and the target says which choice each one stands for. It is `:target` in a menu item and `:action-target` on a widget, and it is written the same way in both:

```clojure
(menu :id theme-menu
  (item :label "Light" :action "app.theme" :target "light")
  (item :label "Dark" :action "app.theme" :target "dark"))

(Gtk.ToggleButton :label "Dark" :action-name "app.theme" :action-target "dark")
```

The kind of value decides the type the action receives, which must be the type the application declared for it:

| Rasma | GVariant type |
|---|---|
| `"light"` | string (`s`) |
| `5` | 32-bit integer (`i`) |
| `1.5` | double (`d`) |
| `true` | boolean (`b`) |

A symbol is an error, because text needs quotes. A target cannot be translated, because the application compares it. `:action-target` can also be a `bind`, like any property.

GtkBuilder writes the type differently on a widget, where a string needs quotes inside the value, and in a menu, where it needs a `type` attribute. Rasma takes care of both.

## 13. Translation

The `_` form marks a string for translation.

```clojure
(Gtk.Label
  :label (_ "Hello, world!"))
```

Rasma preserves the translation marker so the compiler can emit the appropriate GtkBuilder translation attributes.

### Translation options

Options follow the string as keyword/value pairs. They correspond to the `context` and `comments` attributes that GtkBuilder supports on translatable strings:

```clojure
(Gtk.Label
  :label (_ "Open" :context "menu" :comments "The verb, as in open a file"))
```

| Option | Value | GtkBuilder attribute |
|---|---|---|
| `:context` | string | `context` |
| `:comments` | string | `comments` |

### The translation domain

```clojure
(using Gtk 4.0)
(translation-domain "org.example.App")
```

`translation-domain` names the gettext domain that holds the translations of the file. It corresponds to the `domain` attribute of the `<interface>` element, and also applies to the templates of list items in the file.

It is optional. Without it GTK uses the default domain, which an application sets in code with `textdomain`. A library or a plugin needs it, because its translations are not in the domain of the application.

It takes one string, and can only be used at the top level of a file, once. Its place among the other forms does not matter, but it is conventionally written after the `using` forms.

### Plural forms

GtkBuilder has no plural forms, because a number that changes is only known when the application runs. Use a closure, and choose the form in its code with `ngettext`:

```clojure
(Gtk.Label
  :label (bind (closure count_text (lookup selection :n-items) :returns string)))
```

## 14. Comments

Semicolons introduce comments.

```clojure
; This is a comment.

(Gtk.Label
  :label "Hello")
```

## 15. Complete example

The following example brings together the current syntax elements:

```clojure
(using Gtk 4.0)
(using Adw 1)

(menu :id primary-menu
  (section
    (item :label (_ "Preferences")
          :action "app.preferences")

    (item :label (_ "About")
          :action "app.about")))

(template PermissionsWindow
  :extends Adw.ApplicationWindow

  :title (_ "Permissions")
  :default-width 720
  :default-height 560

  (Adw.ToolbarView
    (:top
      (Adw.HeaderBar
        :show-title true

        (:end
          (Gtk.MenuButton
            :icon-name "open-menu-symbolic"
            :menu-model primary-menu))))

    :content
      (Adw.Clamp
        :maximum-size 600

        (Gtk.Box
          :orientation vertical
          :spacing 18
          (margins :block 24)

          (Gtk.Label
            :label (_ "File permissions")
            (styles "title-1")
            :xalign 0)

          (Gtk.Label
            :label (bind template :file_path)
            :ellipsize end
            :xalign 0)

          (app.ConcessioPermissions
            :id permissions
            :permissions (bind template :permissions))

          (Gtk.Box
            :orientation horizontal
            :spacing 12

            (Gtk.Button
              :label (_ "Apply")
              :action-name "win.apply")

            (Gtk.Button
              :label (_ "Undo")
              :action-name "win.undo")))))

  (on close-request window_close_request))
```

This example is illustrative. It assumes the custom type, the application callback, the actions and the bound properties are provided by the application.

## 16. Names

Rasma distinguishes between names that belong to GTK and names that belong to the application.

### Names owned by GTK

Type names, property names, signal names and the property in `notify::default-width` come from GTK, GObject or libadwaita. They are checked against the GIR metadata of the imported namespaces. This includes the properties in `bind`, `lookup`, `set` and `unset`, when the type of the object is known.

The metadata is in files like `Gtk-4.0.gir`, which come with the development packages of the libraries. `(using Gtk 4.0)` names the file. They are looked for in the folders of `GI_GIR_PATH`, and then in `gir-1.0` in the data folders of the system. A missing file is an error. The option `--no-gir` compiles without these checks.

A property that can only be read is an error where it is set, also in `set` and `unset`. It can be used in a `bind` or a `lookup`.

Names are compared exactly as they are spelled in the metadata. Rasma does not normalize `-` and `_`. GObject accepts either separator, but `-` is its canonical form and the one used by GTK and libadwaita, so `:margin-bottom` is correct and `:margin_bottom` is an error, with a message that suggests the correct spelling. If a library registers a name with `_`, that spelling is the correct one.

### Values

The kind of a value has to fit the type of its property:

| Type of the property | Value |
|---|---|
| Boolean | `true` or `false` |
| Whole number | An integer, or for some unsigned properties, such as `:invisible-char`, a string of one character |
| Floating-point number | An integer or a float |
| Text | Anything but an object or a menu |
| Object | An object of that type, or the id of one |
| Image, file, shortcut trigger or shortcut action | The same, or a string that GTK can make one from, like the path of an image |
| Enum | The name of one of its values, like `vertical` |
| Flags | One or more names, like `spellcheck` or `spellcheck\|lowercase` |
| Anything else | Anything but an object or a menu |

An id has to belong to an object in the same file, or in the same template of list items, and that object has to be of the right type.

The names of enum values are those that GTK uses, with `-` between words. The value of a `bind` is not checked, because GTK can convert it.

### Names owned by the application

Application type names are written with `app.` in front and callback names are written in `on` forms. Both are used exactly as the application registers them. Rasma does not convert them, check their style or register them.

Properties of application-defined types cannot be checked, because Rasma has no metadata for them. A template can set properties of its own and connect to signals of its own, so an unknown name in a template is not an error either. The values of the properties it inherits from a library type are checked.

### Warnings

A file that compiles can still get warnings. They never stop it from compiling. Each kind has a name, and can be hidden with `--hide` and that name, or all of them with `--no-warnings`.

| Name | What it means |
|---|---|
| `untranslated-text` | Text for people is a plain string, and not in a `(_ "text")` form. This is checked for properties like `:label` and `:title`, in the forms that hold text, like `strings` and `response`, and in menus. Text without a letter in it is left alone. |
| `unused-library` | A library is declared with `using`, but nothing in the file is from it. |

## 17. Syntax intentionally postponed

The initial language scope is deliberately small.

The following features are postponed:

- `def` and named compile-time constants.
- `component` and `fragment` declarations.
- Parameterized components.
- Compile-time expression evaluation.
- Conditional compilation.

These features introduce additional symbol resolution, evaluation or expansion rules. They can be considered after the core reader, AST, analyzer and XML emitter are established.

### Declaring the properties of application-defined types

A future version may let a template describe the public properties of the widget it defines, for example with a map from property names to types:

```clojure
; Illustrative only. Not part of the initial language.
(template ConcessioPermissions
  :extends Gtk.Box
  :properties {:file-path string
               :permissions int}

  ...)
```

This would allow the analyzer to check the properties an application adds to its own class, including the sources of bindings such as `(bind template :file_path)`. A later step could let one Rasma file import the types that another file defines, so that they can be checked in other files too. The syntax of both is undecided. Declarations would be optional, and a declared list would describe the application's code, never generate it.

### Rare types of action targets

An action target is a string, a 32-bit integer, a double or a boolean (see section 12). Other types that GTK allows, such as unsigned integers, tuples and arrays, cannot be written yet. `(variant 5 :as uint32)` is a likely form for the simple ones.

## 18. Design principles

Rasma follows a few guiding principles:

1. **Declarative:** Describe interfaces rather than implement application behavior.
2. **GTK-aware:** Follow actual GTK, GObject and GtkBuilder semantics.
3. **Small language:** Avoid unnecessary general-purpose programming features.
4. **Predictable:** Keep the syntax and compilation rules straightforward.
5. **Good diagnostics:** Preserve source locations so errors can point to the original `.rsm` source.
6. **Reusable compiler:** Keep the reader, AST, analysis and XML generation independent of the CLI.

## Project information

- Repository: https://github.com/binary-carrots/Rasma
- Implementation: Rust
- Source extension: `.rsm`
- Output: GtkBuilder `.ui` XML
- License: GPL-3.0-or-later