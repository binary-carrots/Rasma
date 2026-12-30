//! Shorthand forms. Each one adds ordinary properties or tags to the object
//! it is in, so nothing after the analyzer knows that shorthand exists.
//!
//! What they add points at the source of the shorthand, so errors show the
//! code the user wrote.

use crate::ast::{Node, Span};
use crate::error::{AttributeOwner, ErrorKind, Expected, Place};
use crate::model::{Attribute, Body, Property, Scalar, Tag, TagContent, Text, Value};
use crate::syntax::Form;

use super::items::Items;
use super::target::TARGET_PROPERTY;
use super::{Analyzer, attribute, is_label, named_tag};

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

    /// `(widgets button1 button2)` becomes a `<widgets>` element, which fills
    /// a `Gtk.SizeGroup`.
    pub(super) fn widgets(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if args.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Widgets), node.span);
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
                TagContent::Tag(Tag {
                    name: "widget".to_string(),
                    attributes: vec![attribute("name", Scalar::symbol(id, span))],
                    content: vec![],
                    span,
                })
            })
            .collect();
        body.tags.push(Tag {
            name: "widgets".to_string(),
            attributes: vec![],
            content,
            span: node.span,
        });
    }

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

    /// `(offsets :low 0.3 :almost-full 0.9)` becomes an `<offsets>` element,
    /// which names the levels of a `Gtk.LevelBar`.
    pub(super) fn offsets(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if args.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Offsets), node.span);
            return;
        }

        let mut offsets = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            let Some(name) = item.as_keyword() else {
                self.unexpected(item, Place::Options, item.span);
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
                self.add_attribute(&mut offsets, offset, AttributeOwner::Offsets);
            }
        }
        let content = offsets
            .into_iter()
            .map(|offset| {
                TagContent::Tag(Tag {
                    name: "offset".to_string(),
                    attributes: vec![
                        attribute("name", Scalar::symbol(&offset.name, offset.name_span)),
                        attribute("value", offset.value),
                    ],
                    content: vec![],
                    span: offset.span,
                })
            })
            .collect();
        body.tags.push(Tag {
            name: "offsets".to_string(),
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

    /// Reads the `:property value` pairs of a form that sets properties.
    fn property_list(&mut self, args: &[Node], owner: AttributeOwner) -> Vec<Attribute<Text>> {
        let mut attributes = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            match item.as_keyword() {
                Some(name) => {
                    let attribute = if name == TARGET_PROPERTY {
                        self.target_attribute(item, name, &mut items)
                    } else {
                        self.text_attribute(item, name, &mut items)
                    };
                    if let Some(attribute) = attribute {
                        self.add_attribute(&mut attributes, attribute, owner);
                    }
                }
                None => self.unexpected(item, Place::Options, item.span),
            }
        }
        attributes
    }
}
