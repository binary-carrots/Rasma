//! Checks that a property can hold the kind of value it is given.
//!
//! GTK only warns about a wrong value when the interface is loaded, and says
//! nothing about some of them: it reads `12.5` as 12 for a whole number.

use crate::ast::Span;
use crate::error::{ErrorKind, FoundValue, PropertyType};
use crate::gir::{Choices, Property as KnownProperty, Repository};
use crate::model::{Property, Scalar, ScalarKind, Text, Value};

use super::{Checker, full_name, suggestion};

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
        } else if let FoundValue::Symbol(text) | FoundValue::String(text) = &found
            && let Some(choices) = known.type_name.as_ref().and_then(|t| self.types.choices(t))
        {
            self.choice(choices, text, span);
        }
    }

    /// Reports each name in `text` that `choices` does not have.
    fn choice(&mut self, choices: &Choices, text: &str, span: Span) {
        let names: Vec<&str> = if choices.is_flags {
            text.split('|').map(str::trim).collect()
        } else {
            vec![text]
        };
        let known: Vec<&str> = choices.values.iter().map(|v| v.name.as_str()).collect();
        for name in names {
            // GTK reads the names in C too
            if choices
                .values
                .iter()
                .any(|v| v.name == name || v.c_name == name)
            {
                continue;
            }
            let kind = ErrorKind::UnknownChoice {
                type_name: choices.name.clone(),
                name: name.to_string(),
                is_flags: choices.is_flags,
                known: known.iter().map(|name| name.to_string()).collect(),
                suggestion: suggestion(name, &known),
            };
            self.report(kind, span);
        }
    }
}

fn scalar_value(scalar: &Scalar) -> FoundValue {
    match &scalar.kind {
        ScalarKind::String(text) => FoundValue::String(text.clone()),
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
        // a record, for example, or a type of a library that is not loaded
        _ => {
            let (library, _) = name.split_once('.')?;
            let is_loaded = types.names_in(library).next().is_some();
            if let Some(choices) = types.choices(name) {
                return Some(PropertyType::Choice {
                    type_name: name.to_string(),
                    known: choices.values.iter().map(|v| v.name.clone()).collect(),
                });
            }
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
            matches!(found, F::Integer)
                || matches!(found, F::String(text) if text.chars().count() == 1)
        }
        PropertyType::Number => matches!(found, F::Integer | F::Float),
        PropertyType::Text => !matches!(found, F::Object(_) | F::Menu),
        PropertyType::Object(expected) => match found {
            F::Object(name) => types.is_a(name, expected),
            F::Menu => !types.is_complete("Gio.Menu") || types.is_a("Gio.Menu", expected),
            // the id of an object, or text that GTK makes one from, like the
            // path of an image
            F::Symbol(_) | F::String(_) | F::Translatable => true,
            F::Integer | F::Float | F::Boolean | F::Vector => false,
        },
        // whether it is one of them is checked on its own
        PropertyType::Choice { .. } => matches!(found, F::Symbol(_) | F::String(_)),
        PropertyType::Other(_) => !matches!(found, F::Object(_) | F::Menu),
    }
}
