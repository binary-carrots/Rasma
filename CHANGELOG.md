# Changelog

## 0.1.0

The first release of Rasma, a small language for describing GTK interfaces. It compiles `.rsm` files to the `.ui` files that GtkBuilder reads.

- **Whole interfaces:** objects, templates, properties, signals, bindings, expressions, menus, list items, action targets and translatable text.
- **Short forms for common things:** `margins`, `styles`, `layout`, `accessibility`, `strings`, `mark`, `response`, `condition` with `set`, and more.
- **Checks against your libraries:** types, properties, signals and values are compared with the GIR files of GTK, libadwaita and the other libraries a file uses.
- **Errors that help:** each one shows the place in your file, says what is wrong and suggests a fix when there is one. All the errors of a stage are shown at once.
- **Warnings** for text that cannot be translated and for libraries that are not used.
- **Works with Meson**, through a custom target.

The language is small and mostly settled, but a later version may still change details.
