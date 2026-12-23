//! `(tag name :attribute value content ...)`, which stands for one custom XML
//! element. Keyword/value pairs are attributes and every other item is
//! content, in any order.

use crate::ast::{Node, NodeKind};
use crate::error::{AttributeOwner, ErrorKind, Expected, Place};
use crate::model::{Attribute, Scalar, Tag, TagContent};
use crate::syntax::Form;

use super::items::Items;
use super::{Analyzer, Head, head};

fn is_tag_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

impl Analyzer<'_> {
    pub(super) fn tag(&mut self, node: &Node, args: &[Node]) -> Option<Tag> {
        let mut items = Items::new(args);
        let Some((name_node, name)) = items.next().and_then(|n| Some((n, n.as_symbol()?))) else {
            self.report(ErrorKind::MalformedForm(Form::Tag), node.span);
            return None;
        };
        if !is_tag_name(name) {
            let name = name.to_string();
            self.report(ErrorKind::InvalidTagName { name }, name_node.span);
            return None;
        }

        let mut attributes = Vec::new();
        let mut content = Vec::new();
        while let Some(item) = items.next() {
            match item.as_keyword() {
                Some(name) => {
                    if let Some(attribute) = self.tag_attribute(item, name, &mut items) {
                        self.add_attribute(&mut attributes, attribute, AttributeOwner::Tag);
                    }
                }
                None => content.extend(self.tag_content(item)),
            }
        }
        Some(Tag {
            name: name.to_string(),
            attributes,
            content,
            span: node.span,
        })
    }

    fn tag_attribute(
        &mut self,
        key: &Node,
        name: &str,
        items: &mut Items,
    ) -> Option<Attribute<Scalar>> {
        let value_node = self.value_of(key, name, items)?;
        let Some(value) = Scalar::from_node(value_node) else {
            self.wrong_value(name, Expected::Scalar, value_node);
            return None;
        };
        Some(Attribute {
            name: name.to_string(),
            value,
            name_span: key.span,
            span: key.span.to(value_node.span),
        })
    }

    fn tag_content(&mut self, node: &Node) -> Option<TagContent> {
        if let Some(text) = self.text(node) {
            return text.map(TagContent::Text);
        }
        match &node.kind {
            NodeKind::Map(_) => self.report(ErrorKind::MapNotSupported, node.span),
            NodeKind::List(items) => match head(items) {
                Head::Special(Form::Tag) => {
                    return self.tag(node, &items[1..]).map(TagContent::Tag);
                }
                Head::Special(form) => self.report(ErrorKind::MisplacedForm(form), node.span),
                _ => self.unexpected(node, Place::Tag, node.span),
            },
            _ => self.unexpected(node, Place::Tag, node.span),
        }
        None
    }
}
