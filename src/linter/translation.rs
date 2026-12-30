//! Finds text for people that cannot be translated.
//!
//! The GIR files do not say which properties hold such text, so their names are
//! listed here. Almost every name means the same in all types, also in those of
//! the application and of other libraries.

use crate::ast::Span;
use crate::model::{
    Attribute, Body, Expression, Menu, MenuChild, Model, Scalar, ScalarKind, Tag, TagContent, Text,
    TypeName, Value,
};
use crate::warning::{Warning, WarningKind};

/// The properties in GTK and libadwaita that hold text for people.
const PROPERTIES: [&str; 43] = [
    "accept-label",
    "accessible-description",
    "accessible-label",
    "alternative-text",
    "body",
    "button-label",
    "cancel-label",
    "comments",
    "custom-tab-label",
    "default-text",
    "description",
    "detail",
    "disabled-text",
    "dropdown-tooltip",
    "heading",
    "indicator-tooltip",
    "label",
    "markup",
    "menu-label",
    "message",
    "other-apps-title",
    "placeholder-text",
    "preview-text",
    "primary-icon-tooltip-markup",
    "primary-icon-tooltip-text",
    "secondary-icon-tooltip-markup",
    "secondary-icon-tooltip-text",
    "secondary-text",
    "section-title",
    "subtitle",
    "tab-label",
    "text",
    "text-lock",
    "text-unlock",
    "title",
    "tooltip",
    "tooltip-lock",
    "tooltip-markup",
    "tooltip-not-authorized",
    "tooltip-text",
    "tooltip-unlock",
    "translator-credits",
    "website-label",
];

/// Whether the property `name` of `owner` holds text for people.
fn is_for_people(owner: Option<&TypeName>, name: &str) -> bool {
    // the only `name` that is shown, and not for the code of the application
    let is_filter = || owner.is_some_and(|owner| owner.is("Gtk", "FileFilter"));
    PROPERTIES.contains(&name) || (name == "name" && is_filter())
}

/// The names in an `accessibility` form that hold text for people.
const ACCESSIBILITY: [&str; 6] = [
    "description",
    "help-text",
    "label",
    "placeholder",
    "role-description",
    "value-text",
];

/// Every text in `model` that should probably be translatable.
pub fn untranslated(model: &Model) -> Vec<Warning> {
    let mut finder = Finder::default();
    for object in &model.objects {
        finder.body(Some(&object.type_name), &object.body);
    }
    if let Some(template) = &model.template {
        finder.body(Some(&template.name), &template.body);
    }
    for menu in &model.menus {
        finder.menu(menu);
    }
    let found = finder.0.into_iter();
    found
        .map(|span| Warning {
            kind: WarningKind::UntranslatedText,
            span,
        })
        .collect()
}

/// Where each text is.
#[derive(Default)]
struct Finder(Vec<Span>);

impl Finder {
    fn body(&mut self, owner: Option<&TypeName>, body: &Body) {
        for property in &body.properties {
            let is_for_people = is_for_people(owner, &property.name);
            match &property.value {
                Value::Text(text) if is_for_people => self.text(text),
                Value::ExpressionBinding(expression) if is_for_people => {
                    self.expression(expression);
                }
                Value::Menu(menu) => self.menu(menu),
                _ => {}
            }
        }
        for tag in &body.tags {
            self.tag(tag);
        }
        for object in body.objects() {
            self.body(Some(&object.type_name), &object.body);
        }
        for template in &body.templates {
            self.body(Some(&template.name), &template.body);
        }
    }

    /// Only text with a letter in it. There is nothing to translate in `0:00`.
    fn text(&mut self, text: &Text) {
        if let Text::Scalar(Scalar {
            kind: ScalarKind::String(content),
            span,
        }) = text
            && content.chars().any(char::is_alphabetic)
        {
            self.0.push(*span);
        }
    }

    /// The fixed values that a property can get. The arguments of a closure are
    /// left alone, because only the application knows what they are for.
    fn expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Constant(text) => self.text(text),
            Expression::Try(options) => options.iter().for_each(|o| self.expression(o)),
            Expression::Object(_)
            | Expression::This
            | Expression::Lookup(_)
            | Expression::Closure(_) => {}
        }
    }

    fn tag(&mut self, tag: &Tag) {
        match tag.name.as_str() {
            "setter" => self.named(tag, "property", &PROPERTIES),
            "items" | "marks" | "responses" => {
                for child in children(tag) {
                    self.content(child);
                }
            }
            "accessibility" => {
                for child in children(tag) {
                    self.named(child, "name", &ACCESSIBILITY);
                }
            }
            _ => {}
        }
    }

    /// The text in `tag`, if its attribute `attribute` is one of `names`.
    fn named(&mut self, tag: &Tag, attribute: &str, names: &[&str]) {
        let name = tag.name_in(attribute);
        if name.is_some_and(|(_, name)| names.contains(&name)) {
            self.content(tag);
        }
    }

    fn content(&mut self, tag: &Tag) {
        for content in &tag.content {
            if let TagContent::Text(text) = content {
                self.text(text);
            }
        }
    }

    fn menu(&mut self, menu: &Menu) {
        self.menu_children(&menu.children);
    }

    fn menu_children(&mut self, children: &[MenuChild]) {
        for child in children {
            match child {
                MenuChild::Item(item) => self.label(&item.attributes),
                MenuChild::Section(group) | MenuChild::Submenu(group) => {
                    self.label(&group.attributes);
                    self.menu_children(&group.children);
                }
            }
        }
    }

    fn label(&mut self, attributes: &[Attribute<Text>]) {
        for attribute in attributes.iter().filter(|a| a.name == "label") {
            self.text(&attribute.value);
        }
    }
}

fn children(tag: &Tag) -> impl Iterator<Item = &Tag> {
    tag.content.iter().filter_map(|content| match content {
        TagContent::Tag(child) => Some(child),
        TagContent::Text(_) => None,
    })
}
