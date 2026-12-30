//! Expressions as XML.

use crate::model::{Expression, Lookup};
use crate::xml::Element;

use super::Emitter;
use super::names::class_name;

impl Emitter {
    /// Puts `expression` in `element`.
    pub(super) fn expression(&mut self, element: Element, expression: &Expression) -> Element {
        match expression {
            // GTK starts from `this` when there is nothing inside a lookup
            Expression::This => element,
            Expression::Object(id) => element.text(self.id(id)),
            Expression::Lookup(lookup) => element.child(self.lookup(lookup)),
            Expression::Constant(_) => self.not_yet("fixed values in expressions", element),
            Expression::Try(_) => self.not_yet("`try`", element),
            Expression::Closure(_) => self.not_yet("`closure`", element),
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
}
