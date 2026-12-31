//! `(set ...)` and `(unset ...)`: what a breakpoint changes.

use crate::ast::{Node, Span};
use crate::error::{AttributeOwner, ErrorKind, Place};
use crate::model::{Attribute, Body, Scalar, Tag, TagContent};
use crate::syntax::Form;

use super::{Analyzer, attribute};

impl Analyzer<'_> {
    /// `(set box :orientation vertical)` becomes one `<setter>` element per
    /// property. Unlike with a plain `tag`, the object can be checked.
    pub(super) fn set(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let Some((object, rest)) = self.changed_object(Form::Set, node, args) else {
            return;
        };
        let attributes = self.property_list(rest, Form::Set);
        for property in &attributes {
            self.refer_to_menu(&property.name, &property.value);
        }
        body.tags.extend(attributes.into_iter().map(|property| {
            Tag::new(
                "setter",
                vec![TagContent::Text(property.value)],
                property.span,
            )
            .with(object.clone())
            .with(attribute(
                "property",
                Scalar::symbol(&property.name, property.name_span),
            ))
        }));
    }

    /// `(unset button :child)` becomes an empty `<setter>` element for each
    /// property, which clears it.
    pub(super) fn unset(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let Some((object, properties)) = self.changed_object(Form::Unset, node, args) else {
            return;
        };
        let mut names: Vec<(&str, Span)> = Vec::new();
        for property in properties {
            let Some(name) = property.as_keyword() else {
                self.unexpected(property, Place::Unset, property.span);
                continue;
            };
            if let Some(&(_, first)) = names.iter().find(|(known, _)| *known == name) {
                let name = name.to_string();
                let owner = AttributeOwner::Form(Form::Unset);
                let kind = ErrorKind::DuplicateAttribute { name, first, owner };
                self.report(kind, property.span);
                continue;
            }
            names.push((name, property.span));
        }
        body.tags.extend(names.into_iter().map(|(name, span)| {
            Tag::new("setter", vec![], span)
                .with(object.clone())
                .with(attribute("property", Scalar::symbol(name, span)))
        }));
    }

    /// Splits the arguments of a `set` or an `unset` into the object it changes,
    /// as an attribute, and the rest. Reports the form if either is missing.
    fn changed_object<'n>(
        &mut self,
        form: Form,
        node: &Node,
        args: &'n [Node],
    ) -> Option<(Attribute<Scalar>, &'n [Node])> {
        let parts = match args {
            [first, rest @ ..] if !rest.is_empty() => first.as_symbol().map(|id| (first, id, rest)),
            _ => None,
        };
        let Some((first, id, rest)) = parts else {
            self.report(ErrorKind::MalformedForm(form), node.span);
            return None;
        };
        self.refer_to_id(id, first.span);
        Some((attribute("object", Scalar::symbol(id, first.span)), rest))
    }
}
