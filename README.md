# Rasma

**A declarative language for describing GTK interfaces.**

Rasma is a language for describing GTK interfaces using a concise, expressive s-expression syntax. It aims to provide a developer-friendly alternative to writing GtkBuilder XML directly, while retaining compatibility with the GTK ecosystem.

Rasma source files (`.rsm`) are compiled into standard GtkBuilder `.ui` XML files.

## Goals

Rasma aims to provide:

- **Readable syntax:** Describe GTK interfaces using a structured s-expression syntax.
- **GtkBuilder compatibility:** Generate standard GtkBuilder XML that works with existing GTK applications.
- **API validation:** Validate GTK, GLib, GObject, and libadwaita types, properties, signals, and relationships.
- **Useful diagnostics:** Provide clear errors with source locations.
- **Build integration:** Support integration with Meson and existing GTK development workflows.
- **Developer tooling:** A highlighter, a language server and a formatter are next.

## Example

```clojure
(using Gtk 4.0)
(using Adw 1)

(template MyWindow :extends Adw.ApplicationWindow
  :title (_ "Hello, Rasma!")
  :default-width 600

  (Adw.ToolbarView
    (:top
      (Adw.HeaderBar))

    :content
      (Gtk.Box
        :orientation vertical

        (Gtk.Label
          :label (_ "Hello, Rasma!")))))
```

The [examples](examples) folder has more, and [docs/spec.md](docs/spec.md) describes the whole language.

## Installing

Download the program for Linux or macOS from the [releases](https://github.com/binary-carrots/Rasma/releases), unpack it, and put `rasma` in a folder of your `PATH`, like `~/.local/bin`. The Linux ones run on every distribution, on x86-64 or ARM (`arm64`) processors.

The macOS ones are not signed, so macOS may refuse to open it after a download in a browser. This allows it:

```bash
xattr -d com.apple.quarantine rasma
```

Or build it yourself, with [Rust](https://rustup.rs) 1.88 or later:

```bash
cargo install --git https://github.com/binary-carrots/Rasma
```

Rasma checks an interface against the `.gir` files of GTK and the other libraries it uses. They come with the development packages:

| System | Command |
|---|---|
| Fedora | `sudo dnf install gtk4-devel libadwaita-devel` |
| openSUSE | `sudo zypper install gtk4-devel libadwaita-devel` |
| Debian, Ubuntu | `sudo apt install libgtk-4-dev libadwaita-1-dev` |
| Arch | `sudo pacman -S gtk4 libadwaita` |
| macOS | `brew install gtk4 libadwaita` |

Without them, `--no-gir` compiles and skips these checks.

## Using it

```bash
rasma window.rsm                           # writes window.ui
rasma window.rsm -o main.ui                # write to another file
rasma --print window.rsm                   # print the result, write nothing
rasma --max-errors 3 window.rsm            # show only the first 3 errors
rasma --hide untranslated-text window.rsm  # hide one kind of warning
rasma --no-warnings window.rsm             # hide all of them
rasma --no-gir window.rsm                  # skip the checks that need .gir files
```

The result is written next to the source. An existing `.ui` file is only replaced if Rasma generated it, unless you name it with `-o`.

### Using it with Meson

Add a target for each file. A mistake in a `.rsm` file then stops the build with a message.

```meson
gnome = import('gnome')
rasma = find_program('rasma')

ui_files = []
foreach name : ['window', 'dialog']
  ui_files += custom_target(name + '-ui',
    input: name + '.rsm',
    output: name + '.ui',
    command: [rasma, '@INPUT@', '-o', '@OUTPUT@'],
  )
endforeach

resources = gnome.compile_resources('app-resources', 'app.gresource.xml',
  dependencies: ui_files,
)
```

The `.gresource.xml` file lists the `.ui` files by name, as `window.ui` and `dialog.ui`.

## Design

Rasma's syntax is made of s-expressions, and takes inspiration from EDN and Clojure's data-oriented approach. It is designed specifically for GTK interface descriptions rather than general-purpose programming.

A file goes through these steps:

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

GTK API metadata, primarily sourced from GObject Introspection (GIR), allows Rasma to validate interface definitions against the actual GTK ecosystem.

## Implementation

Rasma is written in **Rust**.

The project is structured around a reusable compiler library and a command-line interface. Keeping the compiler independent of a graphical application will allow other tools and build systems to integrate with it.

## Development

```bash
git clone https://github.com/binary-carrots/Rasma
cd Rasma
cargo run -- --print examples/hello.rsm  # compile an example
cargo run -- --ast examples/hello.rsm    # print the syntax tree
cargo run -- --model examples/hello.rsm  # print the analyzer's model
cargo test
```

New to the code? Start with [docs/how-it-works.md](docs/how-it-works.md), a guided tour with real traces, a Rust primer and exercises. Before you change something, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Project status

Rasma compiles whole interfaces, and the language is small and mostly settled. A later version may still change details, which the [changelog](CHANGELOG.md) will list.

What does not work yet: `xgettext` does not find the translatable strings in the templates of list items in a `.ui` file.

What is next:

- A highlighter, a language server and a formatter, for GNOME Builder first.
- Extracting translatable strings into a `.pot` file.
- Importing `.ui` files.

## Philosophy

Rasma is intended to complement GTK and GtkBuilder, not replace them.

The goal is to make describing GTK interfaces more pleasant, provide better diagnostics, and preserve compatibility with the tools and libraries GTK developers already use.

## License

Rasma is free software licensed under the **GNU General Public License v3.0 or later** (GPL-3.0-or-later).

See the [LICENSE](LICENSE) file for the full license text.
