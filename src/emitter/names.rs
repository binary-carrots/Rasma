//! The names GTK knows the types of libraries by.

use crate::model::TypeName;

/// The libraries whose types start with something else than the name of the
/// library. The GIR files say the same in `c:identifier-prefixes`.
const PREFIXES: [(&str, &str); 9] = [
    ("GLib", "G"),
    ("GModule", "G"),
    ("GObject", "G"),
    ("Gio", "G"),
    ("GIRepository", "GI"),
    ("GdkPixbuf", "Gdk"),
    ("GdkWayland", "Gdk"),
    ("GdkX11", "Gdk"),
    ("JavaScriptCore", "JSC"),
];

/// The name `Gtk.Box` is registered with, which is `GtkBox`. The type of an
/// application already has the right name.
pub fn class_name(name: &TypeName) -> String {
    let library = name.library.as_deref().unwrap_or_default();
    let prefix = PREFIXES
        .iter()
        .find(|(known, _)| *known == library)
        .map_or(library, |(_, prefix)| prefix);
    format!("{prefix}{}", name.name)
}
