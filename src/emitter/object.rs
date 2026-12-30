//! Objects and templates, with their children and signals.

use crate::model::{Body, Object, Property, Signal, Template, Value};
use crate::xml::Element;

use super::Emitter;
use super::names::class_name;

fn yes_or_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

impl Emitter {
    pub(super) fn object(&mut self, object: &Object) -> Element {
        let id = object.body.id.as_ref().map(|id| id.name.as_str());
        let element = Element::new("object")
            .attribute("class", &class_name(&object.type_name))
            .optional("id", id);
        self.body(element, &object.body)
    }

    pub(super) fn template(&mut self, template: &Template) -> Element {
        let parent = template.extends.as_ref().map(class_name);
        let element = Element::new("template")
            .attribute("class", &class_name(&template.name))
            .optional("parent", parent.as_deref());
        self.body(element, &template.body)
    }

    fn body(&mut self, element: Element, body: &Body) -> Element {
        let mut element = element;
        if !body.templates.is_empty() {
            element = self.not_yet("the templates of list items", element);
        }
        for property in &body.properties {
            element = element.child(self.property(property));
        }
        for tag in &body.tags {
            element = element.child(self.tag(tag));
        }
        for signal in &body.signals {
            element = element.child(self.signal(signal));
        }
        element.children(self.children(body))
    }

    fn property(&mut self, property: &Property) -> Element {
        let tag = match property.value {
            Value::ExpressionBinding(_) => "binding",
            _ => "property",
        };
        let element = Element::new(tag).attribute("name", &property.name);
        self.value(element, &property.value)
    }

    fn signal(&self, signal: &Signal) -> Element {
        Element::new("signal")
            .attribute("name", &signal.name)
            .attribute("handler", &signal.callback)
            .optional("object", signal.object.as_deref().map(|id| self.id(id)))
            .optional("after", signal.after.map(yes_or_no))
            .optional("swapped", signal.swapped.map(yes_or_no))
    }

    /// The children of an object and those in its relations, in the order they
    /// were written.
    fn children(&mut self, body: &Body) -> Vec<Element> {
        let plain = body.children.iter().map(|child| (None, child));
        let related = body.relations.iter().flat_map(|relation| {
            let children = relation.children.iter();
            children.map(|child| (Some(relation.name.as_str()), child))
        });
        let mut children: Vec<(Option<&str>, &Object)> = plain.chain(related).collect();
        children.sort_by_key(|(_, child)| child.span.start.offset);
        children
            .into_iter()
            .map(|(relation, child)| {
                Element::new("child")
                    .optional("type", relation)
                    .child(self.object(child))
            })
            .collect()
    }
}
