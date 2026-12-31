//! `(strings ...)`: the items of a list of strings.

use crate::ast::Node;
use crate::error::{ErrorKind, Place};
use crate::model::{Body, Tag, TagContent};
use crate::syntax::Form;

use super::{Analyzer, is_label};

impl Analyzer<'_> {
    /// `(strings "Violin" (_ "Harp"))` becomes an `<items>` element, which
    /// fills a `Gtk.StringList`.
    pub(super) fn strings(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if args.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Strings), node.span);
            return;
        }

        let mut content = Vec::new();
        for item in args {
            if !is_label(item) {
                self.unexpected(item, Place::Strings, item.span);
                continue;
            }
            if let Some(text) = self.text(item).flatten() {
                content.push(TagContent::Tag(Tag {
                    name: "item".to_string(),
                    attributes: vec![],
                    content: vec![TagContent::Text(text)],
                    span: item.span,
                }));
            }
        }
        body.tags.push(Tag {
            name: "items".to_string(),
            attributes: vec![],
            content,
            span: node.span,
        });
    }
}
