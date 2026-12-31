//! `(widgets ...)`: the widgets of a size group.

use crate::ast::{Node, Span};
use crate::error::{ErrorKind, Place};
use crate::model::{Body, Scalar, Tag, TagContent};
use crate::syntax::Form;

use super::{Analyzer, attribute};

impl Analyzer<'_> {
    /// `(widgets button1 button2)` becomes a `<widgets>` element, which fills
    /// a `Gtk.SizeGroup`.
    pub(super) fn widgets(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if self.reject_empty(Form::Widgets, node, args) {
            return;
        }

        let mut ids: Vec<(&str, Span)> = Vec::new();
        for widget in args {
            let Some(id) = widget.as_symbol() else {
                self.unexpected(widget, Place::Widgets, widget.span);
                continue;
            };
            if let Some(&(_, first)) = ids.iter().find(|(known, _)| *known == id) {
                let id = id.to_string();
                let kind = ErrorKind::DuplicateWidget { id, first };
                self.report(kind, widget.span);
                continue;
            }
            self.refer_to_id(id, widget.span);
            ids.push((id, widget.span));
        }
        let content = ids
            .into_iter()
            .map(|(id, span)| {
                TagContent::Tag(
                    Tag::new("widget", vec![], span)
                        .with(attribute("name", Scalar::symbol(id, span))),
                )
            })
            .collect();
        body.tags.push(Tag::new("widgets", content, node.span));
    }
}
