//! The rules for the names of types, templates and tags, and for references
//! to properties.

use crate::ast::Span;
use crate::model::TypeName;
use crate::syntax::APPLICATION;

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

/// Splits `Namespace.Class` into its two parts. The types of the application
/// look the same, but `app` is not a library.
fn split_library_type(text: &str) -> Option<(&str, &str)> {
    let (namespace, class) = text.split_once('.')?;
    let is_library = namespace != APPLICATION && !namespace.starts_with('_');
    let is_valid = is_library && is_name(namespace, &[]) && is_name(class, &[]);
    is_valid.then_some((namespace, class))
}

fn library_type(text: &str, span: Span) -> Option<TypeName> {
    let (library, name) = split_library_type(text)?;
    Some(TypeName {
        library: Some(library.to_string()),
        name: name.to_string(),
        span,
    })
}

fn application_type(text: &str, span: Span) -> Option<TypeName> {
    is_application_type(text).then(|| TypeName {
        library: None,
        name: text.to_string(),
        span,
    })
}

/// Whether `text` is written like the name of a property, a signal or a form. A
/// type has a dot, and the name of a class a capital letter.
pub fn is_lowercase_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase()) && is_name(text, &['-'])
}

/// The name of an XML element.
pub fn is_tag_name(text: &str) -> bool {
    is_name(text, &['-'])
}

/// Reads the name of an existing type.
pub fn type_name(text: &str, span: Span) -> Option<TypeName> {
    match text.split_once('.') {
        Some((APPLICATION, name)) => application_type(name, span),
        _ => library_type(text, span),
    }
}

/// The type that `text` names if its separator is replaced by a dot, for names
/// like `Gtk/Box` and `Gtk::Box`.
pub fn with_dot(text: &str, span: Span) -> Option<String> {
    let (namespace, name) = text.split_once("::").or_else(|| text.split_once('/'))?;
    let dotted = format!("{namespace}.{name}");
    type_name(&dotted, span).map(|_| dotted)
}

/// Reads the name of a template. A plain name defines an application type,
/// and a dotted one, like `Gtk.ListItem`, is an existing library type.
pub fn template_name(text: &str, span: Span) -> Option<TypeName> {
    library_type(text, span).or_else(|| application_type(text, span))
}

/// Stands in for a name that was reported as invalid, so that the problems
/// inside the form are found in the same run. It never leaves the analyzer,
/// because there is no model when there are errors.
pub fn invalid_name(text: &str, span: Span) -> TypeName {
    TypeName {
        library: None,
        name: text.to_string(),
        span,
    }
}

/// Splits `object.property` into its two parts.
pub fn split_property(text: &str) -> Option<(&str, &str)> {
    let (object, property) = text.split_once('.')?;
    let is_valid = !object.is_empty() && !property.is_empty() && !property.contains('.');
    is_valid.then_some((object, property))
}
