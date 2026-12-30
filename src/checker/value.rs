//! Checks that a property can hold the kind of value it is given.
//!
//! GTK only warns about a wrong value when the interface is loaded, and says
//! nothing about some of them: it reads `12.5` as 12 for a whole number.

use crate::ast::Span;
use crate::error::{ErrorKind, FoundValue, PropertyType};
use crate::gir::{Property as KnownProperty, Repository};
use crate::model::{Property, Scalar, ScalarKind, Text, Value};

use super::{Checker, full_name};

impl Checker<'_> {
    /// Reports the value of `property` if `known`, the property of the library,
    /// cannot hold it.
    pub(super) fn value(&mut self, property: &Property, known: &KnownProperty) {
        let (found, span) = match &property.value {
            Value::Text(text) => return self.text(text, &property.name, property.name_span, known),
            Value::Vector { span, .. } => (FoundValue::Vector, *span),
            Value::Object(object) => {
                let name = &object.type_name;
                // nothing is known about the types of the application
                let Some(name) = full_name(name).filter(|name| self.types.is_complete(name)) else {
                    return;
                };
                (FoundValue::Object(name), object.span)
            }
            Value::Menu(menu) => (FoundValue::Menu, menu.span),
            // what these lead to can be converted, and is only known to GTK
            Value::Binding(_) | Value::ExpressionBinding(_) | Value::Expression(_) => return,
        };
        self.expect(known, found, span, &property.name, property.name_span);
    }

    /// Like [`Checker::value`], for a value that becomes plain text.
    pub(super) fn text(&mut self, text: &Text, name: &str, key: Span, known: &KnownProperty) {
        let (found, span) = match text {
            Text::Scalar(scalar) => (scalar_value(scalar), scalar.span),
            Text::Translatable(translatable) => (FoundValue::Translatable, translatable.span),
            // the analyzer has checked these
            Text::Target(_) => return,
        };
        self.expect(known, found, span, name, key);
    }

    fn expect(
        &mut self,
        known: &KnownProperty,
        found: FoundValue,
        span: Span,
        name: &str,
        key: Span,
    ) {
        let Some(expected) = property_type(self.types, known) else {
            return;
        };
        if !accepts(self.types, &expected, &found) {
            let kind = ErrorKind::WrongPropertyValue {
                property: name.to_string(),
                key,
                expected,
                found,
            };
            self.report(kind, span);
        }
    }
}

fn scalar_value(scalar: &Scalar) -> FoundValue {
    match &scalar.kind {
        ScalarKind::String(text) => FoundValue::String {
            is_character: text.chars().count() == 1,
        },
        ScalarKind::Integer(_) => FoundValue::Integer,
        ScalarKind::Float(_) => FoundValue::Float,
        ScalarKind::Boolean(_) => FoundValue::Boolean,
        ScalarKind::Symbol(name) => FoundValue::Symbol(name.clone()),
    }
}

/// `None` if nothing is known about the values of `property`.
fn property_type(types: &Repository, property: &KnownProperty) -> Option<PropertyType> {
    let name = property.type_name.as_deref()?;
    match name {
        "gboolean" => Some(PropertyType::Boolean),
        "guint" => Some(PropertyType::IntegerOrCharacter),
        "gint" | "gint8" | "guint8" | "gint16" | "guint16" | "gint32" | "guint32" | "gint64"
        | "guint64" | "glong" | "gulong" | "gsize" | "gssize" => Some(PropertyType::Integer),
        "gfloat" | "gdouble" => Some(PropertyType::Number),
        "utf8" | "filename" => Some(PropertyType::Text),
        _ if types.is_complete(name) => Some(PropertyType::Object(name.to_string())),
        // a class that inherits from what is not loaded
        _ if types.get(name).is_some() => None,
        // an enum, for example, or a type of a library that is not loaded
        _ => {
            let (library, _) = name.split_once('.')?;
            let is_loaded = types.names_in(library).next().is_some();
            is_loaded.then(|| PropertyType::Other(name.to_string()))
        }
    }
}

fn accepts(types: &Repository, expected: &PropertyType, found: &FoundValue) -> bool {
    use FoundValue as F;
    match expected {
        PropertyType::Boolean => matches!(found, F::Boolean),
        PropertyType::Integer => matches!(found, F::Integer),
        // the GIR files do not tell a character from a number
        PropertyType::IntegerOrCharacter => {
            matches!(found, F::Integer | F::String { is_character: true })
        }
        PropertyType::Number => matches!(found, F::Integer | F::Float),
        PropertyType::Text => !matches!(found, F::Object(_) | F::Menu),
        PropertyType::Object(expected) => match found {
            F::Object(name) => types.is_a(name, expected),
            F::Menu => !types.is_complete("Gio.Menu") || types.is_a("Gio.Menu", expected),
            // the id of an object, or text that GTK makes one from, like the
            // path of an image
            F::Symbol(_) | F::String { .. } | F::Translatable => true,
            F::Integer | F::Float | F::Boolean | F::Vector => false,
        },
        PropertyType::Other(_) => !matches!(found, F::Object(_) | F::Menu),
    }
}
