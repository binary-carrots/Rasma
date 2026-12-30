//! Expressions as XML.

use crate::model::{Closure, Expression, Lookup, ReturnType, ScalarKind, Text};
use crate::syntax::BasicType;
use crate::xml::Element;

use super::Emitter;
use super::names::{basic_type_name, class_name};

impl Emitter {
    /// Puts `expression` in `element`.
    pub(super) fn expression(&mut self, element: Element, expression: &Expression) -> Element {
        match expression {
            // GTK starts from `this` when there is nothing inside a lookup
            Expression::This => element,
            Expression::Object(id) => element.text(self.id(id)),
            Expression::Lookup(lookup) => element.child(self.lookup(lookup)),
            Expression::Constant(value) => element.child(self.constant(value)),
            Expression::Try(expressions) => {
                element.child(self.expressions(Element::new("try"), expressions))
            }
            Expression::Closure(closure) => element.child(self.closure(closure)),
        }
    }

    /// The last property is the outermost element, and what it is read from
    /// is inside it.
    fn lookup(&mut self, lookup: &Lookup) -> Element {
        let source_type = lookup.source_type.as_ref().map(class_name);
        let element = Element::new("lookup")
            .attribute("name", &lookup.property)
            .optional("type", source_type.as_deref());
        self.expression(element, &lookup.source)
    }

    fn closure(&mut self, closure: &Closure) -> Element {
        let returns = match &closure.returns {
            ReturnType::Basic(basic) => basic_type_name(*basic).to_string(),
            ReturnType::Class(class) => class_name(class),
        };
        let element = Element::new("closure")
            .attribute("type", &returns)
            .attribute("function", &closure.function);
        self.expressions(element, &closure.arguments)
    }

    /// Puts `expressions` in `element`, one after another.
    fn expressions(&mut self, element: Element, expressions: &[Expression]) -> Element {
        let mut element = element;
        for expression in expressions {
            element = self.expression(element, expression);
        }
        element
    }

    /// A fixed value. Without a type, GTK would read it as an id.
    fn constant(&mut self, value: &Text) -> Element {
        let constant_type = basic_type_name(type_of(value));
        let element = Element::new("constant").attribute("type", constant_type);
        self.text(element, value)
    }
}

fn type_of(value: &Text) -> BasicType {
    match value {
        Text::Translatable(_) => BasicType::String,
        Text::Scalar(scalar) | Text::Target(scalar) => match scalar.kind {
            ScalarKind::String(_) | ScalarKind::Symbol(_) => BasicType::String,
            ScalarKind::Integer(_) => BasicType::Int,
            ScalarKind::Float(_) => BasicType::Double,
            ScalarKind::Boolean(_) => BasicType::Bool,
        },
    }
}
