//! Menus.
//!
//! ```text
//! (menu primary-menu
//!   (section
//!     {:label (_ "Preferences") :action "app.preferences"}))
//! ```
//!
//! An item is a map of attributes. A section or a submenu has its own
//! attributes as keyword pairs, followed by what it contains.

use crate::ast::{Node, NodeKind};
use crate::error::{AttributeOwner, ErrorKind, Expected, Place};
use crate::model::{Attribute, Id, Menu, MenuChild, MenuGroup, MenuItem, Text};
use crate::syntax::{Form, TEMPLATE_ID};

use super::Analyzer;
use super::items::Items;

impl Analyzer<'_> {
    pub(super) fn menu(&mut self, node: &Node, args: &[Node]) -> Option<Menu> {
        let mut items = Items::new(args);
        let Some((id_node, id)) = items.next().and_then(|n| Some((n, n.as_symbol()?))) else {
            self.report(ErrorKind::MalformedForm(Form::Menu), node.span);
            return None;
        };
        if id == TEMPLATE_ID {
            self.report(ErrorKind::ReservedId, id_node.span);
        } else {
            self.define_id(id, id_node.span);
        }

        let mut children = Vec::new();
        while let Some(item) = items.next() {
            if item.is_keyword() {
                self.unexpected(item, Place::Menu, item.span);
                // skip the value too, so that one mistake is reported once
                items.next_value();
            } else {
                children.extend(self.menu_child(item));
            }
        }
        Some(Menu {
            id: Id {
                name: id.to_string(),
                span: id_node.span,
            },
            children,
            span: node.span,
        })
    }

    fn menu_child(&mut self, node: &Node) -> Option<MenuChild> {
        match &node.kind {
            NodeKind::Map(entries) => return self.menu_item(node, entries).map(MenuChild::Item),
            NodeKind::List(items) => match items.first().and_then(Node::as_symbol) {
                Some("section") => {
                    let group = self.menu_group(node, &items[1..], AttributeOwner::Section);
                    return Some(MenuChild::Section(group));
                }
                Some("submenu") => {
                    let group = self.menu_group(node, &items[1..], AttributeOwner::Submenu);
                    return Some(MenuChild::Submenu(group));
                }
                _ => self.unexpected(node, Place::Menu, node.span),
            },
            _ => self.unexpected(node, Place::Menu, node.span),
        }
        None
    }

    fn menu_item(&mut self, node: &Node, entries: &[(Node, Node)]) -> Option<MenuItem> {
        if entries.is_empty() {
            self.report(ErrorKind::EmptyMenuItem, node.span);
            return None;
        }
        let mut attributes = Vec::new();
        for (key, value) in entries {
            match key.as_keyword() {
                Some(name) => {
                    if let Some(attribute) = self.menu_attribute(key, name, value) {
                        self.add_attribute(&mut attributes, attribute, AttributeOwner::MenuItem);
                    }
                }
                None => self.unexpected(key, Place::MenuItem, key.span),
            }
        }
        Some(MenuItem {
            attributes,
            span: node.span,
        })
    }

    fn menu_group(&mut self, node: &Node, args: &[Node], owner: AttributeOwner) -> MenuGroup {
        let mut attributes = Vec::new();
        let mut children = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            match item.as_keyword() {
                Some(name) => {
                    if let Some(value) = self.value_of(item, name, &mut items)
                        && let Some(attribute) = self.menu_attribute(item, name, value)
                    {
                        self.add_attribute(&mut attributes, attribute, owner);
                    }
                }
                None => children.extend(self.menu_child(item)),
            }
        }
        MenuGroup {
            attributes,
            children,
            span: node.span,
        }
    }

    fn menu_attribute(
        &mut self,
        key: &Node,
        name: &str,
        value_node: &Node,
    ) -> Option<Attribute<Text>> {
        let Some(value) = self.text(value_node) else {
            self.wrong_value(name, Expected::MenuValue, value_node);
            return None;
        };
        Some(Attribute {
            name: name.to_string(),
            value: value?,
            name_span: key.span,
            span: key.span.to(value_node.span),
        })
    }
}
