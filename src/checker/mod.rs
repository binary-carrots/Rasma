//! Compares the model with what the types of the libraries have, from their GIR
//! files. This is the only stage that knows about [`crate::gir`].
//!
//! Only what is certainly wrong is reported. Rasma knows nothing about the types
//! of the application, so what they have is left alone. A template can also set
//! properties of its own, next to those of the type it extends.

mod expression;
mod ids;
mod type_names;
mod value;

pub use type_names::suggest_types;

use crate::ast::Span;
use crate::error::{Error, ErrorKind, Usage};
use crate::gir::{Property as KnownProperty, Repository};
use crate::model::{
    Attribute, Body, Menu, Model, Object, Scalar, Signal, Tag, TagContent, Template, TypeName,
    Value,
};
use crate::suggest;
use crate::syntax::Form;
use ids::Ids;

/// Checks everything in `model`. Returns every error in source order.
pub fn check(model: &Model, types: &Repository) -> Vec<Error> {
    let mut errors = document(types, &model.objects, model.template.as_ref(), &model.menus);
    errors.sort_by_key(|error| error.span.start.offset);
    errors
}

/// Checks one document: the file, or the template of a list item, which has ids
/// of its own.
fn document(
    types: &Repository,
    objects: &[Object],
    template: Option<&Template>,
    menus: &[Menu],
) -> Vec<Error> {
    let mut checker = Checker {
        types,
        errors: Vec::new(),
        ids: Ids::new(types, objects, template, menus),
    };
    for object in objects {
        checker.object(object);
    }
    if let Some(template) = template {
        checker.template(template);
    }
    checker.errors
}

/// The type of a `menu` form.
const MENU: &str = "Gio.Menu";

const WIDGET: &str = "Gtk.Widget";

/// The tags that only a widget can have, with the form that each comes from.
const WIDGET_TAGS: [(&str, Form); 3] = [
    ("accessibility", Form::Accessibility),
    ("layout", Form::Layout),
    ("style", Form::Styles),
];

/// What is known about the type of an object.
#[derive(Debug, Clone, PartialEq)]
struct Owner {
    /// The closest type that a library defines, like `Gtk.Box`.
    type_name: String,
    /// Whether the application extends it, and can have added to it.
    is_extended: bool,
}

impl Owner {
    /// `None` if the type is of the application, or not known completely.
    fn new(types: &Repository, name: &TypeName) -> Option<Owner> {
        let type_name = full_name(name)?;
        types.is_complete(&type_name).then_some(Owner {
            type_name,
            is_extended: false,
        })
    }

    fn of_template(types: &Repository, template: &Template) -> Option<Owner> {
        // the template of a list item has the name of an existing type
        Owner::new(types, &template.name).or_else(|| {
            let parent = Owner::new(types, template.extends.as_ref()?)?;
            Some(Owner {
                is_extended: true,
                ..parent
            })
        })
    }

    /// The type of a `menu` form.
    fn of_menu(types: &Repository) -> Option<Owner> {
        types.is_complete(MENU).then(|| Owner {
            type_name: MENU.to_string(),
            is_extended: false,
        })
    }
}

fn full_name(name: &TypeName) -> Option<String> {
    let library = name.library.as_ref()?;
    Some(format!("{library}.{}", name.name))
}

/// The name closest to `name`. GTK writes names with `-`, so a `_` is the first
/// thing to correct.
fn suggestion(name: &str, known: &[&str]) -> Option<String> {
    let dashed = name.replace('_', "-");
    if dashed != name && known.contains(&dashed.as_str()) {
        return Some(dashed);
    }
    suggest::closest(name, known.iter().copied()).map(str::to_string)
}

/// The object and the property that a `<setter>` changes.
fn setter(tag: &Tag) -> Option<(&str, &Attribute<Scalar>, &str)> {
    let (_, id) = tag.name_in("object").filter(|_| tag.name == "setter")?;
    let (attribute, property) = tag.name_in("property")?;
    Some((id, attribute, property))
}

struct Checker<'a> {
    types: &'a Repository,
    errors: Vec<Error>,
    /// The ids in this document.
    ids: Ids,
}

impl<'a> Checker<'a> {
    fn report(&mut self, kind: ErrorKind, span: Span) {
        self.errors.push(Error { kind, span });
    }

    fn object(&mut self, object: &Object) {
        self.type_name(&object.type_name);
        self.body(&object.body, Owner::new(self.types, &object.type_name));
    }

    fn template(&mut self, template: &Template) {
        self.type_name(&template.name);
        if let Some(parent) = &template.extends {
            self.type_name(parent);
        }
        self.body(&template.body, Owner::of_template(self.types, template));
    }

    /// Reports `name` if its library does not have it.
    fn type_name(&mut self, name: &TypeName) {
        let (Some(library), Some(full)) = (&name.library, full_name(name)) else {
            return;
        };
        if self.types.get(&full).is_some() {
            return;
        }
        let known: Vec<&str> = self.types.names_in(library).collect();
        let kind = ErrorKind::UnknownType {
            library: library.clone(),
            suggestion: suggestion(&full, &known),
            name: full,
        };
        self.report(kind, name.span);
    }

    fn body(&mut self, body: &Body, owner: Option<Owner>) {
        self.properties(body, owner.as_ref());
        for signal in &body.signals {
            self.signal(signal, owner.as_ref());
        }
        for tag in &body.tags {
            self.setter(tag);
            self.widget_tag(tag, owner.as_ref());
        }
        for object in body.objects() {
            self.object(object);
        }
        for template in &body.templates {
            self.errors
                .extend(document(self.types, &[], Some(template), &[]));
        }
    }

    fn properties(&mut self, body: &Body, owner: Option<&Owner>) {
        // one shorthand form can set several properties
        let mut broken: Vec<Form> = Vec::new();
        for property in &body.properties {
            match &property.value {
                Value::Binding(binding) => {
                    let source = self.ids.owner(&binding.source).cloned();
                    let name = &binding.property;
                    self.property(source, name, binding.property_span, Usage::Plain);
                }
                Value::ExpressionBinding(expression) | Value::Expression(expression) => {
                    self.expression(expression);
                }
                Value::Text(_) | Value::Vector { .. } | Value::Object(_) | Value::Menu(_) => {}
            }
            if property.from.is_some_and(|form| broken.contains(&form)) {
                continue;
            }
            let usage = property.from.map_or(Usage::Plain, Usage::Shorthand);
            let errors_before = self.errors.len();
            let owner = owner.cloned();
            if let Some(known) = self.property(owner, &property.name, property.name_span, usage) {
                if self.is_writable(known, property.name_span) {
                    self.value(property, known);
                }
            } else if self.errors.len() > errors_before {
                broken.extend(property.from);
            }
        }
    }

    /// Reports `signal` if `owner` does not have it. The property in
    /// `notify::title` is checked too.
    fn signal(&mut self, signal: &Signal, owner: Option<&Owner>) {
        // what the application adds to a type is not known
        let Some(owner) = owner.filter(|owner| !owner.is_extended) else {
            return;
        };
        let (name, detail) = match signal.name.split_once("::") {
            Some((name, detail)) => (name, Some(detail)),
            None => (signal.name.as_str(), None),
        };
        let known = self.types.signals(&owner.type_name);
        let Some((_, found)) = known.get(name) else {
            let names: Vec<&str> = known.keys().copied().collect();
            let kind = ErrorKind::UnknownSignal {
                type_name: owner.type_name.clone(),
                signal: name.to_string(),
                suggestion: suggestion(name, &names),
            };
            self.report(kind, signal.name_span);
            return;
        };
        if let ("notify", Some(property)) = (name, detail) {
            let owner = Some(owner.clone());
            self.property(owner, property, signal.name_span, Usage::Plain);
        } else if detail.is_some() && !found.detailed {
            let signal_name = name.to_string();
            let kind = ErrorKind::SignalDetail {
                signal: signal_name,
            };
            self.report(kind, signal.name_span);
        }
    }

    /// The property that a breakpoint changes.
    fn setter(&mut self, tag: &Tag) {
        if let Some((id, attribute, property)) = setter(tag) {
            let owner = self.ids.owner(id).cloned();
            let span = attribute.value.span;
            let known = self
                .property(owner, property, span, Usage::Plain)
                .filter(|known| self.is_writable(known, span));
            // `unset` makes one without a value
            if let (Some(known), [TagContent::Text(text)]) = (known, tag.content.as_slice()) {
                self.text(text, property, span, known);
            }
        }
    }

    /// Whether `known` can be set. Reports it if not.
    fn is_writable(&mut self, known: &KnownProperty, span: Span) -> bool {
        if !known.writable {
            let property = known.name.clone();
            self.report(ErrorKind::ReadOnlyProperty { property }, span);
        }
        known.writable
    }

    /// Reports a tag that only a widget can have, if `owner` is not one. GTK
    /// does not load a file with such a tag on anything else.
    fn widget_tag(&mut self, tag: &Tag, owner: Option<&Owner>) {
        let form = WIDGET_TAGS.iter().find(|(name, _)| *name == tag.name);
        // the application can add a tag of its own to a type
        let owner = owner.filter(|owner| !owner.is_extended);
        if let (Some(&(_, form)), Some(owner)) = (form, owner)
            && self.types.get(WIDGET).is_some()
            && !self.types.is_a(&owner.type_name, WIDGET)
        {
            let type_name = owner.type_name.clone();
            self.report(ErrorKind::NotAWidget { form, type_name }, tag.span);
        }
    }

    /// Finds the property `name` of `owner`, or reports that there is none.
    /// Returns `None` too if the owner is not known well enough to say.
    fn property(
        &mut self,
        owner: Option<Owner>,
        name: &str,
        span: Span,
        usage: Usage,
    ) -> Option<&'a KnownProperty> {
        let owner = owner?;
        let known = self.types.properties(&owner.type_name);
        if let Some((_, property)) = known.get(name) {
            return Some(property);
        }
        if !owner.is_extended {
            let names: Vec<&str> = known.keys().copied().collect();
            let signal = name.strip_prefix("on-").unwrap_or(name);
            let is_signal = self.types.signals(&owner.type_name).contains_key(signal);
            let kind = ErrorKind::UnknownProperty {
                signal: is_signal.then(|| signal.to_string()),
                property: name.to_string(),
                usage,
                suggestion: suggestion(name, &names),
                type_name: owner.type_name,
            };
            self.report(kind, span);
        }
        None
    }
}

#[cfg(test)]
mod tests;
