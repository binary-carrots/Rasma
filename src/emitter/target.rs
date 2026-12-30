//! Action targets as the text of a GVariant, which is how GTK reads them.

use crate::model::{Scalar, ScalarKind};

/// The value on its own, from which GTK can tell the type.
pub(super) fn variant(value: &Scalar) -> String {
    match &value.kind {
        ScalarKind::String(text) | ScalarKind::Symbol(text) => quoted(text),
        ScalarKind::Integer(value) => value.to_string(),
        // unlike `to_string`, this keeps the `.0` that makes 1.0 a double
        ScalarKind::Float(value) => format!("{value:?}"),
        ScalarKind::Boolean(value) => value.to_string(),
    }
}

/// The name of the type, which a menu needs as well.
pub(super) fn variant_type(value: &Scalar) -> &'static str {
    match value.kind {
        ScalarKind::String(_) | ScalarKind::Symbol(_) => "s",
        ScalarKind::Integer(_) => "i",
        ScalarKind::Float(_) => "d",
        ScalarKind::Boolean(_) => "b",
    }
}

fn quoted(text: &str) -> String {
    let text = text
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("'{text}'")
}
