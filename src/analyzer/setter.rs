//! `(set ...)` and `(unset ...)`: what a breakpoint changes.

use crate::ast::{Node, Span};
use crate::error::{AttributeOwner, ErrorKind, Place};
use crate::model::{Body, Scalar, Tag, TagContent};
use crate::syntax::Form;

use super::{Analyzer, attribute};

impl Analyzer<'_> {
    /// `(set box :orientation vertical)` becomes one `<setter>` element per
    /// property. Unlike with a plain `tag`, the object can be checked.
    pub(super) fn set(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let Some((id_node, id, rest)) = args
            .split_first()
            .and_then(|(first, rest)| Some((first, first.as_symbol()?, rest)))
            .filter(|(_, _, rest)| !rest.is_empty())
        else {
            self.report(ErrorKind::MalformedForm(Form::Set), node.span);
            return;
        };
        self.refer_to_id(id, id_node.span);
        let attributes = self.property_list(rest, AttributeOwner::Set);
        for property in &attributes {
            self.refer_to_menu(&property.name, &property.value);
        }
        body.tags.extend(attributes.into_iter().map(|property| Tag {
            name: "setter".to_string(),
            attributes: vec![
                attribute("object", Scalar::symbol(id, id_node.span)),
                attribute(
                    "property",
                    Scalar::symbol(&property.name, property.name_span),
                ),
            ],
            content: vec![TagContent::Text(property.value)],
            span: property.span,
        }));
    }

    /// `(unset button :child)` becomes an empty `<setter>` element for each
    /// property, which clears it.
    pub(super) fn unset(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let Some((id_node, id, properties)) = args
            .split_first()
            .and_then(|(first, rest)| Some((first, first.as_symbol()?, rest)))
            .filter(|(_, _, rest)| !rest.is_empty())
        else {
            self.report(ErrorKind::MalformedForm(Form::Unset), node.span);
            return;
        };
        self.refer_to_id(id, id_node.span);
        let mut names: Vec<(&str, Span)> = Vec::new();
        for property in properties {
            let Some(name) = property.as_keyword() else {
                self.unexpected(property, Place::Unset, property.span);
                continue;
            };
            if let Some(&(_, first)) = names.iter().find(|(known, _)| *known == name) {
                let name = name.to_string();
                let owner = AttributeOwner::Unset;
                let kind = ErrorKind::DuplicateAttribute { name, first, owner };
                self.report(kind, property.span);
                continue;
            }
            names.push((name, property.span));
        }
        body.tags.extend(names.into_iter().map(|(name, span)| Tag {
            name: "setter".to_string(),
            attributes: vec![
                attribute("object", Scalar::symbol(id, id_node.span)),
                attribute("property", Scalar::symbol(name, span)),
            ],
            content: vec![],
            span,
        }));
    }
}
