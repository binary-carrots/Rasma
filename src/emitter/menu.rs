//! Menus as XML.

use crate::model::{Attribute, Menu, MenuChild, Text};
use crate::xml::Element;

use super::Emitter;
use super::target;

impl Emitter {
    pub(super) fn menu(&mut self, menu: &Menu) -> Element {
        let id = menu.id.as_ref().map(|id| id.name.as_str());
        let element = Element::new("menu").optional("id", id);
        self.menu_part(element, &[], &menu.children)
    }

    /// Puts the attributes and the children of a part of a menu in `element`.
    fn menu_part(
        &mut self,
        element: Element,
        attributes: &[Attribute<Text>],
        children: &[MenuChild],
    ) -> Element {
        let mut element = element;
        for attribute in attributes {
            element = element.child(self.menu_attribute(attribute));
        }
        for child in children {
            element = element.child(match child {
                MenuChild::Item(item) => {
                    self.menu_part(Element::new("item"), &item.attributes, &[])
                }
                MenuChild::Section(group) => {
                    self.menu_part(Element::new("section"), &group.attributes, &group.children)
                }
                MenuChild::Submenu(group) => {
                    self.menu_part(Element::new("submenu"), &group.attributes, &group.children)
                }
            });
        }
        element
    }

    fn menu_attribute(&mut self, attribute: &Attribute<Text>) -> Element {
        let element = Element::new("attribute").attribute("name", &attribute.name);
        match &attribute.value {
            // without a type, GTK reads every attribute as a string
            Text::Target(value) => element
                .attribute("type", target::variant_type(value))
                .text(&target::variant(value)),
            text => self.text(element, text),
        }
    }
}
