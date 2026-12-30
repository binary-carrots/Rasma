# Rasma

**A declarative language for describing GTK interfaces.**

Rasma is an EDN-inspired language for describing GTK interfaces using a concise, expressive syntax. It aims to provide a developer-friendly alternative to writing GtkBuilder XML directly, while retaining compatibility with the GTK ecosystem.

Rasma source files (`.rsm`) are intended to be compiled into standard GtkBuilder `.ui` XML files.

## Goals

Rasma aims to provide:

- **Readable syntax:** Describe GTK interfaces using a structured, Lisp-inspired syntax.
- **GtkBuilder compatibility:** Generate standard GtkBuilder XML that works with existing GTK applications.
- **API validation:** Validate GTK, GLib, GObject, and libadwaita types, properties, signals, and relationships.
- **Useful diagnostics:** Provide clear errors with source locations.
- **Build integration:** Support integration with Meson and existing GTK development workflows.
- **Developer tooling:** Eventually provide formatting, import capabilities, and a graphical editor.

## Example

The following illustrates the intended Rasma syntax:

```clojure
(using Gtk 4.0)
(using Adw 1)

(template MyWindow :extends Adw.ApplicationWindow
  :title "Hello, Rasma!"
  :default-width 600

  (Adw.ToolbarView
    (:top
      (Adw.HeaderBar))

    :content
      (Gtk.Box
        :orientation vertical

        (Gtk.Label
          :label "Hello, Rasma!"))))
```

*This is a design example. The complete parser and compiler are still under development.*

## Design

Rasma takes inspiration from EDN and Clojure's data-oriented approach to syntax, but it is designed specifically for GTK interface descriptions rather than general-purpose programming.

Its intended compilation pipeline is:

```text
.rsm source
    |
    v
Reader / Parser
    |
    v
Abstract Syntax Tree
    |
    v
Analysis and Validation
    |
    v
GtkBuilder XML Emitter
    |
    v
.ui output
```

GTK API metadata, primarily sourced from GObject Introspection (GIR), will eventually allow Rasma to validate interface definitions against the actual GTK ecosystem.

## Implementation

Rasma is written in **Rust**.

The project is structured around a reusable compiler library and a command-line interface. Keeping the compiler independent of a graphical application will allow other tools and build systems to integrate with it.

## Development

### Requirements

- [Rust](https://rustup.rs) 1.88 or later

### Running

Clone the repository:

```bash
git clone https://github.com/binary-carrots/Rasma
cd Rasma
```

Run the project:

```bash
cargo run -- examples/hello.rsm             # writes examples/hello.ui
```

The result is written next to the source. An existing `.ui` file is only replaced if Rasma generated it, unless you name it with `-o`.

Options:

```bash
cargo run -- hello.rsm -o main.ui           # write to another file
cargo run -- --print examples/hello.rsm     # print the result, write nothing
cargo run -- --ast examples/hello.rsm       # print the syntax tree
cargo run -- --model examples/hello.rsm     # print the analyzer's model
cargo run -- --max-errors 10 file.rsm       # show more than 3 errors
```

The `examples/` folder has a few files to try. The language is described in [docs/spec.md](docs/spec.md).

New to the code? Start with [docs/how-it-works.md](docs/how-it-works.md), a guided tour with real traces, a Rust primer and exercises. Before you change something, read [CONTRIBUTING.md](CONTRIBUTING.md).

### Running tests

```bash
cargo test
```

## Project status

<mark>Early development</mark>

Rasma is actively being developed. What works:

- **Reader:** strings with escapes, lists, vectors, maps, keywords, numbers with range checks, comments, and source spans on everything.
- **Analyzer:** objects, properties, children, relations, templates, signals, bindings, expressions, translatable strings, the translation domain, custom tags, the shorthand forms (`margins`, `layout`, `accessibility`, `styles`, `strings`, `widgets`, `offsets`, `mark`, `response`, `condition`, `set`, `unset`), menus, ids and references. It collects every error it finds.
- **Diagnostics:** errors are data, and a renderer turns them into readable messages with the source line and a caret.
- **Emitter:** writes objects, templates, properties, children, relations, signals, translatable strings, custom tags, the shorthand forms, menus, action targets, bindings to one property and lookups as GtkBuilder XML. `try`, `closure` and the templates of list items are not written yet, and a file that uses them is refused.
- **Command line:** compiles a file or reports its errors, or prints the tree or the model.

Validation against GIR metadata has not been implemented yet.

## Roadmap

- [x] Establish the project structure.
- [x] Implement the reader: tokens, strings, collections, spans.
- [x] Introduce AST nodes and source spans.
- [x] Report errors as data, with readable messages.
- [x] Analyze the structure of a file: forms, ids, references, shorthand, menus.
- [ ] Add GIR-based GTK API validation.
- [ ] Generate GtkBuilder XML.
- [ ] Integrate with Meson.
- [x] Support expressions in bindings.
- [ ] Implement formatting and `.ui` import.
- [ ] Explore graphical editor tooling.

## Philosophy

Rasma is intended to complement GTK and GtkBuilder, not replace them.

The goal is to make describing GTK interfaces more pleasant, provide better diagnostics, and preserve compatibility with the tools and libraries GTK developers already use.

## License

Rasma is free software licensed under the **GNU General Public License v3.0 or later** (GPL-3.0-or-later).

See the [LICENSE](LICENSE) file for the full license text.
