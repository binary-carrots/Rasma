//! Finds size groups that hold a widget and something inside it.
//!
//! GTK crashes on these without a message: the size of the outer widget
//! depends on the inner one, which the group gives the size of the outer one.

use std::collections::BTreeMap;

use crate::error::{Error, ErrorKind};
use crate::model::{Attribute, Body, Model, Object, Scalar, ScalarKind};
use crate::model::{TagContent, Template, TypeName, Value};
use crate::syntax::TEMPLATE_ID;

/// An id in a `widgets` form.
type Widget<'m> = &'m Attribute<Scalar>;

/// The size groups of one document, and what its widgets are inside of.
#[derive(Default)]
struct Document<'m> {
    /// The ids around each id, from the outside in.
    around: BTreeMap<&'m str, Vec<&'m str>>,
    groups: Vec<Vec<Widget<'m>>>,
    /// A template in an object is a document of its own.
    templates: Vec<&'m Template>,
}

/// Every widget that is in a size group with a widget around it.
pub fn nested_widgets(model: &Model) -> Vec<Error> {
    let mut document = Document::default();
    for object in &model.objects {
        document.object(object, &[]);
    }
    if let Some(template) = &model.template {
        document.template(template);
    }
    document.errors()
}

/// Whether the size of `object` does not count for the widgets around it. A
/// popover is a window of its own.
fn is_popover(object: &Object) -> bool {
    let name = &object.type_name;
    name.is("Gtk", "Popover") || name.is("Gtk", "PopoverMenu")
}

fn id_of(widget: Widget<'_>) -> Option<&str> {
    match &widget.value.kind {
        ScalarKind::Symbol(id) => Some(id),
        _ => None,
    }
}

impl<'m> Document<'m> {
    fn object(&mut self, object: &'m Object, around: &[&'m str]) {
        let around = if is_popover(object) { &[] } else { around };
        let id = object.body.id.as_ref().map(|id| id.name.as_str());
        self.body(&object.body, id, Some(&object.type_name), around);
    }

    fn template(&mut self, template: &'m Template) {
        let extends = template.extends.as_ref();
        self.body(&template.body, Some(TEMPLATE_ID), extends, &[]);
    }

    /// Notes everything in `body`, which belongs to an object of the type
    /// `type_name`, or to a template that extends it.
    fn body(
        &mut self,
        body: &'m Body,
        id: Option<&'m str>,
        type_name: Option<&TypeName>,
        around: &[&'m str],
    ) {
        let is = |name| type_name.is_some_and(|type_name| type_name.is("Gtk", name));
        if let Some(id) = id {
            self.around.insert(id, around.to_vec());
        }
        if is("SizeGroup") {
            self.groups.push(widgets(body));
        }
        self.templates.extend(&body.templates);

        // whether a scrolled window asks for the size of its content depends
        // on its properties, so its content is left alone
        let inside: Vec<&str> = if is("ScrolledWindow") {
            vec![]
        } else {
            around.iter().copied().chain(id).collect()
        };
        let related = body.relations.iter().flat_map(|r| &r.children);
        for child in body.children.iter().chain(related) {
            self.object(child, &inside);
        }
        for property in &body.properties {
            if let Value::Object(object) = &property.value {
                // the popover can be of an application type
                let is_apart = property.name == "popover";
                self.object(object, if is_apart { &[] } else { &inside });
            }
        }
    }

    fn errors(&self) -> Vec<Error> {
        let here = self.groups.iter().flat_map(|group| {
            group
                .iter()
                .filter_map(|widget| self.nested_widget(group, widget))
        });
        let templates = self.templates.iter().flat_map(|template| {
            let mut document = Document::default();
            document.template(template);
            document.errors()
        });
        here.chain(templates).collect()
    }

    /// The error for `widget`, if another widget of `group` is around it. That
    /// is the closest one, if there are several.
    fn nested_widget(&self, group: &[Widget], widget: Widget) -> Option<Error> {
        let inner = id_of(widget)?;
        let mut around = self.around.get(inner)?.iter().rev();
        let outer = around.find(|outer| group.iter().any(|other| id_of(other) == Some(**outer)))?;
        Some(Error {
            kind: ErrorKind::NestedWidgets {
                inner: inner.to_string(),
                outer: outer.to_string(),
            },
            span: widget.value.span,
        })
    }
}

/// The widgets of a size group, which can have several `widgets` forms.
fn widgets(body: &Body) -> Vec<Widget<'_>> {
    let tags = body.tags.iter().filter(|tag| tag.name == "widgets");
    tags.flat_map(|tag| &tag.content)
        .filter_map(|content| match content {
            TagContent::Tag(widget) => widget.attributes.iter().find(|a| a.name == "name"),
            TagContent::Text(_) => None,
        })
        .collect()
}
