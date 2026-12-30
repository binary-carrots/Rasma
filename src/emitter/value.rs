//! The values of properties, and texts.

use crate::model::{Binding, Scalar, ScalarKind, Text, Value};
use crate::syntax::TEMPLATE_ID;
use crate::xml::Element;

use super::Emitter;
use super::target;

impl Emitter {
    /// Puts `value` in `element`, which is a `<property>`.
    pub(super) fn value(&mut self, element: Element, value: &Value) -> Element {
        match value {
            Value::Text(text) => self.text(element, text),
            Value::Vector { items, .. } => {
                let lines: Vec<String> = items.iter().map(|item| self.scalar(item)).collect();
                element.text(&lines.join("\n"))
            }
            Value::Object(object) => {
                let object = self.object(object);
                element.child(object)
            }
            Value::Binding(binding) => self.binding(element, binding),
            Value::ExpressionBinding(expression) | Value::Expression(expression) => {
                self.expression(element, expression)
            }
            Value::Menu(menu) => element.child(self.menu(menu)),
        }
    }

    /// Turns `element` into a binding, which is all in its attributes.
    fn binding(&self, element: Element, binding: &Binding) -> Element {
        let flags: Vec<&str> = [
            (binding.sync_create, "sync-create"),
            (binding.inverted, "invert-boolean"),
            (binding.bidirectional, "bidirectional"),
        ]
        .into_iter()
        .filter_map(|(is_set, flag)| is_set.then_some(flag))
        .collect();
        let flags = (!flags.is_empty()).then(|| flags.join("|"));
        element
            .attribute("bind-source", self.id(&binding.source))
            .attribute("bind-property", &binding.property)
            .optional("bind-flags", flags.as_deref())
    }

    /// Puts `text` in `element`, with the attributes a translation needs.
    pub(super) fn text(&mut self, element: Element, text: &Text) -> Element {
        match text {
            Text::Scalar(scalar) => element.text(&self.scalar(scalar)),
            Text::Translatable(text) => element
                .attribute("translatable", "yes")
                .optional("context", text.context.as_deref())
                .optional("comments", text.comments.as_deref())
                .text(&text.text),
            Text::Target(value) => element.text(&target::variant(value)),
        }
    }

    pub(super) fn scalar(&self, scalar: &Scalar) -> String {
        match &scalar.kind {
            ScalarKind::String(text) => text.clone(),
            ScalarKind::Integer(value) => value.to_string(),
            ScalarKind::Float(value) => value.to_string(),
            ScalarKind::Boolean(value) => value.to_string(),
            ScalarKind::Symbol(name) => self.id(name).to_string(),
        }
    }

    /// What GTK calls the object `id`. The template is known by the name of its
    /// class.
    pub(super) fn id<'a>(&'a self, id: &'a str) -> &'a str {
        match &self.template {
            Some(class) if id == TEMPLATE_ID => class,
            _ => id,
        }
    }
}
