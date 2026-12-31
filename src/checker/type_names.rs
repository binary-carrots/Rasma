//! Finds the type that is meant by a name without its library, like `SizeGroup`.

use crate::error::{Error, ErrorKind};
use crate::gir::Repository;
use crate::suggest;

/// Adds the types that may be meant to each error about the name of a type that
/// has none yet.
/// `libraries` are those that the file declares.
pub fn suggest_types(errors: &mut [Error], libraries: &[&str], types: &Repository) {
    for error in errors {
        if let ErrorKind::InvalidTypeName {
            name, suggestions, ..
        } = &mut error.kind
            && suggestions.is_empty()
        {
            *suggestions = meant_by(name, libraries, types);
        }
    }
}

/// The types called `name` in the libraries, such as `Gtk.HeaderBar` and
/// `Adw.HeaderBar`, or else the one with the closest name.
fn meant_by(name: &str, libraries: &[&str], types: &Repository) -> Vec<String> {
    let known: Vec<(&str, &str)> = libraries
        .iter()
        .flat_map(|library| types.names_in(library))
        .filter_map(|full| Some((full, full.split_once('.')?.1)))
        .collect();
    // `GtkBox` is the name in C and in the XML
    let is_same = |full: &str, class: &str| {
        name.eq_ignore_ascii_case(class) || name.eq_ignore_ascii_case(&full.replace('.', ""))
    };
    let same: Vec<String> = known
        .iter()
        .filter(|(full, class)| is_same(full, class))
        .map(|(full, _)| full.to_string())
        .collect();
    if !same.is_empty() {
        return same;
    }
    let closest = suggest::closest(name, known.iter().map(|(_, class)| *class));
    let types = known.iter().filter(|(_, class)| Some(*class) == closest);
    types.map(|(full, _)| full.to_string()).collect()
}
