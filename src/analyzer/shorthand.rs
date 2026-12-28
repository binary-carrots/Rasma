//! Shorthand forms. Each one adds ordinary properties or tags to the object
//! it is in, so nothing after the analyzer knows that shorthand exists.
//!
//! What they add points at the source of the shorthand, so errors show the
//! code the user wrote.

use crate::ast::{Node, NodeKind, Span};
use crate::error::{AttributeOwner, ErrorKind, Expected, Place};
use crate::model::{Attribute, Body, Property, Scalar, Tag, TagContent, Text, Value};
use crate::syntax::Form;

use super::Analyzer;
use super::items::Items;
use super::names::split_property;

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

fn attribute(name: &str, value: Scalar) -> Attribute<Scalar> {
    let span = value.span;
    Attribute {
        name: name.to_string(),
        value,
        name_span: span,
        span,
    }
}

/// One entry of a `setters` map.
struct Setter<'n> {
    target: &'n str,
    object: &'n str,
    property: &'n str,
    span: Span,
    value: &'n Node,
}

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

    /// `(styles ["suggested-action" "pill"])` becomes a `<style>` element,
    /// which, unlike the `:css-classes` property, keeps the classes the
    /// widget adds itself.
    pub(super) fn styles(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let classes = match args {
            [
                Node {
                    kind: NodeKind::Vector(classes),
                    ..
                },
            ] if !classes.is_empty() => classes,
            _ => {
                self.report(ErrorKind::MalformedForm(Form::Styles), node.span);
                return;
            }
        };

        let mut content = Vec::new();
        for class in classes {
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
        let mut attributes = Vec::new();
        let mut items = Items::new(rest);
        while let Some(item) = items.next() {
            match item.as_keyword() {
                Some(name) => {
                    if let Some(attribute) = self.text_attribute(item, name, &mut items) {
                        self.add_attribute(&mut attributes, attribute, AttributeOwner::Set);
                    }
                }
                None => self.unexpected(item, Place::Options, item.span),
            }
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

    /// `(setters {box.orientation vertical})` becomes one `<setter>` element
    /// per entry. Unlike with a plain `tag`, the objects can be checked.
    pub(super) fn setters(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let entries = match args {
            [
                Node {
                    kind: NodeKind::Map(entries),
                    ..
                },
            ] if !entries.is_empty() => entries,
            _ => {
                self.report(ErrorKind::MalformedForm(Form::Setters), node.span);
                return;
            }
        };

        let errors_before = self.errors.len();
        let mut setters: Vec<Setter> = Vec::new();
        for (key, value) in entries {
            let Some((target, object, property)) = setter_target(key) else {
                self.report(ErrorKind::MalformedForm(Form::Setters), key.span);
                continue;
            };
            // a setter takes the same values as a menu attribute
            if !Expected::MenuValue.accepts(value) {
                self.unexpected(value, Place::Setters, value.span);
            } else if let Some(first) = setters.iter().find(|setter| setter.target == target) {
                self.report(
                    ErrorKind::DuplicateOption {
                        form: Form::Setters,
                        name: target.to_string(),
                        first: first.span,
                    },
                    key.span,
                );
            } else {
                setters.push(Setter {
                    target,
                    object,
                    property,
                    span: key.span,
                    value,
                });
            }
        }
        if self.errors.len() > errors_before {
            return;
        }

        for setter in setters {
            self.refer_to_id(setter.object, setter.span);
            self.refer_to_menu(setter.property, setter.value);
            let value = self.text(setter.value).flatten();
            body.tags.push(Tag {
                name: "setter".to_string(),
                attributes: vec![
                    attribute("object", Scalar::symbol(setter.object, setter.span)),
                    attribute("property", Scalar::symbol(setter.property, setter.span)),
                ],
                content: value.map(TagContent::Text).into_iter().collect(),
                span: setter.span,
            });
        }
    }
}

/// Splits a key written `object.property` into the whole and its two parts.
fn setter_target(key: &Node) -> Option<(&str, &str, &str)> {
    let target = key.as_symbol()?;
    let (object, property) = split_property(target)?;
    Some((target, object, property))
}
