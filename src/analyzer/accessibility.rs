//! `(accessibility ...)`: what a widget tells a screen reader.
//!
//! GTK sorts these names into properties, relations and states, and each has
//! its own XML element. No name is in two groups, so the source does not have
//! to say which one it means.

use crate::ast::{Node, NodeKind};
use crate::error::{AttributeOwner, ErrorKind, Expected, Place};
use crate::model::{Attribute, Body, Scalar, Tag, TagContent, Text};
use crate::suggest;
use crate::syntax::Form;

use super::items::Items;
use super::{Analyzer, named_tag};

/// The names in `Gtk.AccessibleProperty`.
const PROPERTIES: [&str; 20] = [
    "autocomplete",
    "description",
    "has-popup",
    "help-text",
    "key-shortcuts",
    "label",
    "level",
    "modal",
    "multi-line",
    "multi-selectable",
    "orientation",
    "placeholder",
    "read-only",
    "required",
    "role-description",
    "sort",
    "value-max",
    "value-min",
    "value-now",
    "value-text",
];

/// The names in `Gtk.AccessibleRelation` that refer to another widget.
const REFERENCES: [&str; 14] = [
    "active-descendant",
    "controlled-by",
    "controls",
    "described-by",
    "description-for",
    "details",
    "details-for",
    "error-message",
    "error-message-for",
    "flow-from",
    "flow-to",
    "label-for",
    "labelled-by",
    "owns",
];

/// The other names in `Gtk.AccessibleRelation`, which hold a number or a text.
const POSITIONS: [&str; 10] = [
    "col-count",
    "col-index",
    "col-index-text",
    "col-span",
    "pos-in-set",
    "row-count",
    "row-index",
    "row-index-text",
    "row-span",
    "set-size",
];

/// The names in `Gtk.AccessibleState`.
const STATES: [&str; 9] = [
    "busy", "checked", "disabled", "expanded", "hidden", "invalid", "pressed", "selected",
    "visited",
];

/// Each group of names, with the XML element it is written as.
const GROUPS: [(&str, &[&str]); 4] = [
    ("property", &PROPERTIES),
    ("relation", &REFERENCES),
    ("relation", &POSITIONS),
    ("state", &STATES),
];

/// The XML element that `name` is written as, if GTK knows the name.
fn element_of(name: &str) -> Option<&'static str> {
    GROUPS
        .iter()
        .find(|(_, names)| names.contains(&name))
        .map(|(element, _)| *element)
}

impl Analyzer<'_> {
    /// `(accessibility :label "Close" :described-by hint)` becomes an
    /// `<accessibility>` element.
    pub(super) fn accessibility(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if args.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Accessibility), node.span);
            return;
        }

        let mut attributes = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            let Some(name) = item.as_keyword() else {
                self.unexpected(item, Place::Options, item.span);
                continue;
            };
            if element_of(name).is_none() {
                self.unknown_accessibility_name(item, name);
                // its value is not a mistake of its own
                items.next_value();
                continue;
            }
            let attribute = if REFERENCES.contains(&name) {
                self.reference_attribute(item, name, &mut items)
            } else {
                self.text_attribute(item, name, &mut items)
            };
            if let Some(attribute) = attribute {
                self.add_attribute(&mut attributes, attribute, AttributeOwner::Accessibility);
            }
        }
        let content = attributes
            .into_iter()
            .filter_map(|named| {
                let element = element_of(&named.name)?;
                Some(TagContent::Tag(named_tag(element, named)))
            })
            .collect();
        body.tags.push(Tag {
            name: "accessibility".to_string(),
            attributes: vec![],
            content,
            span: node.span,
        });
    }

    fn unknown_accessibility_name(&mut self, key: &Node, name: &str) {
        let known = GROUPS.iter().flat_map(|(_, names)| names.iter().copied());
        self.report(
            ErrorKind::UnknownAccessibilityName {
                name: name.to_string(),
                suggestion: suggest::closest(name, known).map(str::to_string),
            },
            key.span,
        );
    }

    /// Reads a relation to another widget, whose value is one id. GTK allows
    /// several in code, but keeps only the last one it reads from a file.
    fn reference_attribute(
        &mut self,
        key: &Node,
        name: &str,
        items: &mut Items,
    ) -> Option<Attribute<Text>> {
        let value = self.value_of(key, name, Some(Expected::Symbol), items)?;
        let Some(id) = value.as_symbol() else {
            if matches!(value.kind, NodeKind::Vector(_)) {
                let name = name.to_string();
                self.report(ErrorKind::ListInRelation { name }, value.span);
            } else {
                self.wrong_value(name, Expected::Symbol, value);
            }
            return None;
        };
        self.refer_to_id(id, value.span);
        Some(Attribute {
            name: name.to_string(),
            value: Text::Scalar(Scalar::symbol(id, value.span)),
            name_span: key.span,
            span: key.span.to(value.span),
        })
    }
}
