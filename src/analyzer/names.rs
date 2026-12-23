//! The rules for the names of types, templates and tags, and for references
//! to properties.

use crate::ast::Span;
use crate::model::{Origin, TypeName};

/// A letter or underscore, followed by letters, digits, underscores and any
/// of `extra`.
fn is_name(text: &str, extra: &[char]) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || extra.contains(&c))
}

/// Names the type system of GTK allows, which has no dots.
fn is_application_type(text: &str) -> bool {
    is_name(text, &['+', '-'])
}

/// `Namespace.Class`. GTK does not allow a dot in the name of a type, so a
/// dotted name can only come from a library.
fn is_library_type(text: &str) -> bool {
    text.split_once('.').is_some_and(|(namespace, class)| {
        !namespace.starts_with('_') && is_name(namespace, &[]) && is_name(class, &[])
    })
}

/// The name of an XML element.
pub fn is_tag_name(text: &str) -> bool {
    is_name(text, &['-'])
}

/// Reads the name of an existing type.
pub fn type_name(text: &str, span: Span) -> Option<TypeName> {
    let (name, origin) = match text.strip_prefix("app/") {
        Some(name) if is_application_type(name) => (name, Origin::App),
        None if is_library_type(text) => (text, Origin::Library),
        _ => return None,
    };
    Some(TypeName {
        name: name.to_string(),
        origin,
        span,
    })
}

/// Reads the name of a template. A plain name defines an application type,
/// and a dotted one, like `Gtk.ListItem`, is an existing library type.
pub fn template_name(text: &str, span: Span) -> Option<TypeName> {
    let origin = if is_library_type(text) {
        Origin::Library
    } else if is_application_type(text) {
        Origin::App
    } else {
        return None;
    };
    Some(TypeName {
        name: text.to_string(),
        origin,
        span,
    })
}

/// Stands in for a name that was reported as invalid, so that the problems
/// inside the form are found in the same run. It never leaves the analyzer,
/// because there is no model when there are errors.
pub fn invalid_name(text: &str, span: Span) -> TypeName {
    TypeName {
        name: text.to_string(),
        origin: Origin::App,
        span,
    }
}

/// Splits `object.property` into its two parts.
pub fn split_property(text: &str) -> Option<(&str, &str)> {
    let (object, property) = text.split_once('.')?;
    let is_valid = !object.is_empty() && !property.is_empty() && !property.contains('.');
    is_valid.then_some((object, property))
}
