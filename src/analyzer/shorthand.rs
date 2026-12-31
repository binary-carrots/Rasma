//! Shorthand forms that any widget can have. Each one adds ordinary properties or tags to the object
//! it is in, so nothing after the analyzer knows that shorthand exists.
//!
//! What they add points at the source of the shorthand, so errors show the
//! code the user wrote.

use crate::ast::Node;
use crate::error::{AttributeOwner, ErrorKind, Expected, Place};
use crate::model::{Body, Property, Scalar, Tag, TagContent, Text, Value};
use crate::syntax::Form;

use super::{Analyzer, attribute, named_tag};

/// Each side, with the options that set it from the most specific to the most
/// general.
const MARGIN_SIDES: [(&str, [&str; 3]); 4] = [
    ("margin-top", ["top", "block", "all"]),
    ("margin-bottom", ["bottom", "block", "all"]),
    ("margin-start", ["start", "inline", "all"]),
    ("margin-end", ["end", "inline", "all"]),
];

const MARGIN_OPTIONS: [(&str, Expected); 7] = [
    ("all", Expected::Integer),
    ("inline", Expected::Integer),
    ("block", Expected::Integer),
    ("top", Expected::Integer),
    ("bottom", Expected::Integer),
    ("start", Expected::Integer),
    ("end", Expected::Integer),
];

impl Analyzer<'_> {
    /// `(margins :all 12 :top 24)` sets the margin properties. The more
    /// specific option wins, whatever the order.
    pub(super) fn margins(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let Some(options) = self.options(Form::Margins, args, &MARGIN_OPTIONS) else {
            return;
        };
        if options.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Margins), node.span);
        }
        for (property, deciding) in MARGIN_SIDES {
            let given = deciding.iter().find_map(|option| options.get(option));
            if let Some(option) = given
                && let Some(value) = Scalar::from_node(option.value)
            {
                self.add_property(
                    body,
                    Property {
                        name: property.to_string(),
                        value: Value::Text(Text::Scalar(value)),
                        from: Some(Form::Margins),
                        name_span: option.key.span,
                        span: option.key.span.to(option.value.span),
                    },
                );
            }
        }
    }

    /// `(layout :column 1 :row 0)` becomes a `<layout>` element, which places
    /// a widget in its parent. Any name is accepted, because the valid ones
    /// depend on the parent.
    pub(super) fn layout(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if args.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Layout), node.span);
            return;
        }

        let content = self
            .property_list(args, AttributeOwner::Layout)
            .into_iter()
            .map(|property| TagContent::Tag(named_tag("property", property)))
            .collect();
        body.tags.push(Tag {
            name: "layout".to_string(),
            attributes: vec![],
            content,
            span: node.span,
        });
    }

    /// `(styles "suggested-action" "pill")` becomes a `<style>` element,
    /// which, unlike the `:css-classes` property, keeps the classes the
    /// widget adds itself.
    pub(super) fn styles(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if args.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Styles), node.span);
            return;
        }

        let mut content = Vec::new();
        for class in args {
            match Scalar::from_node(class).filter(|_| class.as_string().is_some()) {
                Some(name) => content.push(TagContent::Tag(Tag {
                    name: "class".to_string(),
                    attributes: vec![attribute("name", name)],
                    content: vec![],
                    span: class.span,
                })),
                None => self.unexpected(class, Place::Styles, class.span),
            }
        }
        body.tags.push(Tag {
            name: "style".to_string(),
            attributes: vec![],
            content,
            span: node.span,
        });
    }
}
