//! Menus.
//!
//! ```text
//! (menu :id primary-menu
//!   (section
//!     (item :label (_ "Preferences") :action "app.preferences")))
//! ```
//!
//! Items, sections and submenus have attributes, written as keyword pairs.
//! Sections and submenus also contain other parts of the menu.

use crate::ast::{Node, NodeKind};
use crate::error::{AttributeOwner, ErrorKind, Expected, Place};
use crate::model::{Attribute, Menu, MenuChild, MenuGroup, MenuItem, Text};

use super::Analyzer;
use super::items::Items;

impl Analyzer<'_> {
    /// A menu at the top level, which needs an id for anything to use it.
    pub(super) fn top_level_menu(&mut self, node: &Node, args: &[Node]) -> Menu {
        let errors_before = self.errors.len();
        let menu = self.menu(node, args);
        // another error may be the reason that there is no id
        if menu.id.is_none() && self.errors.len() == errors_before {
            self.report(ErrorKind::MissingMenuId, node.span);
        }
        menu
    }

    pub(super) fn menu(&mut self, node: &Node, args: &[Node]) -> Menu {
        let mut id = None;
        let mut children = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            match item.as_keyword() {
                Some("id") => {
                    if let Some((name, span)) = self.symbol_value(item, "id", &mut items) {
                        self.set_id(&mut id, name, span);
                    }
                }
                Some(_) => {
                    self.unexpected(item, Place::Menu, item.span);
                    // skip the value too, so that one mistake is reported once
                    items.next_value();
                }
                None => children.extend(self.menu_child(item)),
            }
        }
        Menu {
            id,
            children,
            span: node.span,
        }
    }

    fn menu_child(&mut self, node: &Node) -> Option<MenuChild> {
        if let NodeKind::List(items) = &node.kind {
            match items.first().and_then(Node::as_symbol) {
                Some("item") => return self.menu_item(node, &items[1..]).map(MenuChild::Item),
                Some("section") => {
                    let group = self.menu_group(node, &items[1..], AttributeOwner::Section);
                    return Some(MenuChild::Section(group));
                }
                Some("submenu") => {
                    let group = self.menu_group(node, &items[1..], AttributeOwner::Submenu);
                    return Some(MenuChild::Submenu(group));
                }
                _ => {}
            }
        }
        self.unexpected(node, Place::Menu, node.span);
        None
    }

    fn menu_item(&mut self, node: &Node, args: &[Node]) -> Option<MenuItem> {
        if args.is_empty() {
            self.report(ErrorKind::EmptyMenuItem, node.span);
            return None;
        }
        let mut attributes = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            match item.as_keyword() {
                Some(name) => {
                    if let Some(attribute) = self.menu_attribute(item, name, &mut items) {
                        self.add_attribute(&mut attributes, attribute, AttributeOwner::MenuItem);
                    }
                }
                None => self.unexpected(item, Place::MenuItem, item.span),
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
                    if let Some(attribute) = self.menu_attribute(item, name, &mut items) {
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

    /// Reads the attribute `key`, taking its value from the front of `items`.
    fn menu_attribute(
        &mut self,
        key: &Node,
        name: &str,
        items: &mut Items,
    ) -> Option<Attribute<Text>> {
        let value_node = self.value_of(key, name, items)?;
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
