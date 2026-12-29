//! The templates of list items, inside a `Gtk.BuilderListItemFactory`.

use crate::ast::Node;
use crate::error::ErrorKind;
use crate::model::{Body, Template};

use super::names::template_name;
use super::{Analyzer, Document};

/// The types a `Gtk.BuilderListItemFactory` can make, and whether each has a
/// `child` property.
const ITEM_TYPES: [(&str, bool); 4] = [
    ("ListItem", true),
    ("ListHeader", true),
    ("ColumnViewCell", true),
    ("ColumnViewRow", false),
];

impl Analyzer<'_> {
    /// Analyzes the template of a list item factory. Its items are not
    /// widgets, so GTK aborts if one has a child; they have a `child`
    /// property instead.
    pub(super) fn item_template(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if let Some(existing) = body.templates.first() {
            let first = existing.span;
            self.report(ErrorKind::MultipleItemTemplates { first }, node.span);
            return;
        }
        let Some(template) = self.nested_template(node, args) else {
            return;
        };
        let name = &template.name;
        let written = name.span.text(self.source);
        let item_type = ITEM_TYPES
            .iter()
            .find(|(item, _)| name.library.as_deref() == Some("Gtk") && name.name == *item);
        if let Some(&(_, has_child)) = item_type {
            let children = template.body.children.iter().map(|child| child.span);
            let relations = template.body.relations.iter().map(|relation| relation.span);
            for span in children.chain(relations) {
                self.report(ErrorKind::ChildOfItemTemplate { has_child }, span);
            }
        } else if template_name(written, name.span).is_some() {
            // any other name has been reported as invalid already
            let name = written.to_string();
            self.report(ErrorKind::InvalidItemTemplate { name }, template.name.span);
        }
        body.templates.push(template);
    }

    /// Analyzes a template inside an object, which has ids of its own.
    fn nested_template(&mut self, node: &Node, args: &[Node]) -> Option<Template> {
        let outer = self.current;
        self.current = self.documents.len();
        self.documents.push(Document {
            is_template: true,
            ..Document::default()
        });
        let template = self.template(node, args);
        self.current = outer;
        template
    }
}
