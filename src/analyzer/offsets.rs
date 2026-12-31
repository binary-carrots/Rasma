//! `(offsets ...)`: the named levels of a level bar.

use crate::ast::Node;
use crate::error::{AttributeOwner, Expected, Place};
use crate::model::{Attribute, Body, Scalar, Tag, TagContent};
use crate::syntax::Form;

use super::items::Items;
use super::{Analyzer, attribute};

impl Analyzer<'_> {
    /// `(offsets :low 0.3 :almost-full 0.9)` becomes an `<offsets>` element,
    /// which names the levels of a `Gtk.LevelBar`.
    pub(super) fn offsets(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if self.reject_empty(Form::Offsets, node, args) {
            return;
        }

        let mut offsets = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            let Some(name) = item.as_keyword() else {
                self.unexpected(item, Place::Options(Form::Offsets), item.span);
                continue;
            };
            let Some(value) = self.value_of(item, name, Some(Expected::Amount), &mut items) else {
                continue;
            };
            if !Expected::Amount.accepts(value) {
                self.wrong_value(name, Expected::Amount, value);
                continue;
            }
            if let Some(amount) = Scalar::from_node(value) {
                let offset = Attribute {
                    name: name.to_string(),
                    value: amount,
                    name_span: item.span,
                    span: item.span.to(value.span),
                };
                self.add_attribute(&mut offsets, offset, AttributeOwner::Form(Form::Offsets));
            }
        }
        let content = offsets
            .into_iter()
            .map(|offset| {
                TagContent::Tag(
                    Tag::new("offset", vec![], offset.span)
                        .with(attribute(
                            "name",
                            Scalar::symbol(&offset.name, offset.name_span),
                        ))
                        .with(attribute("value", offset.value)),
                )
            })
            .collect();
        body.tags.push(Tag::new("offsets", content, node.span));
    }
}
