//! Objects and templates, and the forms directly inside them.

use crate::ast::{Node, NodeKind, Span};
use crate::error::{ErrorKind, Expected, Found, Place};
use crate::model::{
    Body, Id, Object, Property, Relation, ScalarKind, Signal, Template, Text, TypeName, Value,
};
use crate::syntax::{Form, TEMPLATE_ID, THIS_ID};

use super::items::Items;
use super::names::{invalid_name, template_name, type_name};
use super::target::TARGET_PROPERTY;
use super::{Analyzer, Document, Head, head};

/// The types a `Gtk.BuilderListItemFactory` can make, and whether each has a
/// `child` property.
const ITEM_TYPES: [(&str, bool); 4] = [
    ("ListItem", true),
    ("ListHeader", true),
    ("ColumnViewCell", true),
    ("ColumnViewRow", false),
];

/// What is inside an object or a template, while it is being read.
#[derive(Default)]
struct Contents {
    body: Body,
    extends: Option<TypeName>,
}

/// What a list of contents belongs to.
#[derive(Clone, Copy)]
enum Owner<'a> {
    Object(&'a TypeName),
    Template,
}

impl Owner<'_> {
    /// Whether this is an object of the type `library.name`.
    fn is(self, library: &str, name: &str) -> bool {
        match self {
            Owner::Object(owner) => owner.library.as_deref() == Some(library) && owner.name == name,
            Owner::Template => false,
        }
    }

    /// Whether `property` can hold an expression. In GTK and libadwaita every
    /// property that does is called `expression`. The properties of an
    /// application type are not known.
    fn can_hold_expression(self, property: &str) -> bool {
        property == "expression"
            || match self {
                Owner::Object(owner) => owner.library.is_none(),
                Owner::Template => true,
            }
    }
}

impl Analyzer<'_> {
    /// Analyzes `(name args ...)`, where `name` is not a special form.
    pub(super) fn object(
        &mut self,
        node: &Node,
        name_node: &Node,
        name: &str,
        args: &[Node],
    ) -> Object {
        let type_name = type_name(name, name_node.span).unwrap_or_else(|| {
            self.report(
                ErrorKind::InvalidTypeName {
                    name: name.to_string(),
                },
                name_node.span,
            );
            invalid_name(name, name_node.span)
        });
        self.need_library_of(&type_name);
        let body = self.contents(args, Owner::Object(&type_name)).body;
        Object {
            type_name,
            body,
            span: node.span,
        }
    }

    pub(super) fn template(&mut self, node: &Node, args: &[Node]) -> Option<Template> {
        let Some((name_node, name, rest)) = args
            .split_first()
            .and_then(|(first, rest)| Some((first, first.as_symbol()?, rest)))
        else {
            self.report(ErrorKind::MalformedForm(Form::Template), node.span);
            return None;
        };
        let name = template_name(name, name_node.span).unwrap_or_else(|| {
            self.report(
                ErrorKind::InvalidTemplateName {
                    name: name.to_string(),
                },
                name_node.span,
            );
            invalid_name(name, name_node.span)
        });
        self.need_library_of(&name);
        let contents = self.contents(rest, Owner::Template);
        Some(Template {
            name,
            extends: contents.extends,
            body: contents.body,
            span: node.span,
        })
    }

    /// Analyzes the template of a list item factory. Its items are not
    /// widgets, so GTK aborts if one has a child; they have a `child`
    /// property instead.
    fn item_template(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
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

    fn contents(&mut self, args: &[Node], owner: Owner) -> Contents {
        let mut contents = Contents::default();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            match &item.kind {
                NodeKind::Keyword(name) if name == "id" => {
                    if let Some((id, span)) = self.symbol_value(item, name, &mut items) {
                        self.set_id(&mut contents.body.id, id, span);
                    }
                }
                NodeKind::Keyword(name)
                    if matches!(owner, Owner::Template) && name == "extends" =>
                {
                    if let Some((parent, span)) = self.symbol_value(item, name, &mut items) {
                        self.set_extends(&mut contents, parent, span, item);
                    }
                }
                NodeKind::Keyword(name) => {
                    if let Some(property) = self.property(owner, item, name, &mut items) {
                        self.add_property(&mut contents.body, property);
                    }
                }
                NodeKind::List(list) => self.list_in_object(&mut contents.body, owner, item, list),
                NodeKind::Map(_) => self.report(ErrorKind::MapNotSupported, item.span),
                _ => self.unexpected(item, Place::Object, item.span),
            }
        }
        contents
    }

    /// Takes the value of a keyword that needs a symbol.
    pub(super) fn symbol_value<'n>(
        &mut self,
        key: &Node,
        name: &str,
        items: &mut Items<'n>,
    ) -> Option<(&'n str, Span)> {
        let value = self.value_of(key, name, items)?;
        let symbol = value.as_symbol();
        if symbol.is_none() {
            self.wrong_value(name, Expected::Symbol, value);
        }
        Some((symbol?, value.span))
    }

    /// Defines `id` and stores it in `slot`, the id of an object or a menu.
    pub(super) fn set_id(&mut self, slot: &mut Option<Id>, id: &str, span: Span) {
        if let Some(existing) = slot {
            self.report(
                ErrorKind::DuplicateProperty {
                    name: "id".to_string(),
                    first: existing.span,
                    from: None,
                    first_from: None,
                },
                span,
            );
        } else if id == TEMPLATE_ID || id == THIS_ID {
            let name = id.to_string();
            self.report(ErrorKind::ReservedId { name }, span);
        } else {
            self.define_id(id, span);
            *slot = Some(Id {
                name: id.to_string(),
                span,
            });
        }
    }

    fn set_extends(&mut self, contents: &mut Contents, parent: &str, span: Span, key: &Node) {
        if let Some(existing) = &contents.extends {
            self.report(
                ErrorKind::DuplicateExtends {
                    first: existing.span.text(self.source).to_string(),
                },
                key.span,
            );
        } else {
            match type_name(parent, span) {
                Some(parent) => {
                    self.need_library_of(&parent);
                    contents.extends = Some(parent);
                }
                None => self.report(
                    ErrorKind::InvalidTypeName {
                        name: parent.to_string(),
                    },
                    span,
                ),
            }
        }
    }

    fn property(
        &mut self,
        owner: Owner,
        key: &Node,
        name: &str,
        items: &mut Items,
    ) -> Option<Property> {
        let value_node = self.value_of(key, name, items)?;
        let value = if owner.can_hold_expression(name)
            && let Some(expression) = self.expression(value_node)
        {
            Value::Expression(expression?)
        } else if name == TARGET_PROPERTY && value_node.head_symbol() != Some(Form::Bind.name()) {
            Value::Text(self.target(name, value_node)?)
        } else {
            self.value(value_node)?
        };
        if let Value::Text(text) = &value {
            self.refer_to_menu(name, text);
        }
        Some(Property {
            name: name.to_string(),
            value,
            from: None,
            name_span: key.span,
            span: key.span.to(value_node.span),
        })
    }

    /// A symbol as the value of a property that holds a menu is an id.
    pub(super) fn refer_to_menu(&mut self, property: &str, value: &Text) {
        if matches!(property, "menu-model" | "extra-menu")
            && let Text::Scalar(value) = value
            && let ScalarKind::Symbol(id) = &value.kind
        {
            self.refer_to_id(id, value.span);
        }
    }

    pub(super) fn add_property(&mut self, body: &mut Body, property: Property) {
        match body.properties.iter().find(|p| p.name == property.name) {
            Some(existing) => self.report(
                ErrorKind::DuplicateProperty {
                    name: property.name,
                    first: existing.name_span,
                    from: property.from,
                    first_from: existing.from,
                },
                property.name_span,
            ),
            None => body.properties.push(property),
        }
    }

    fn list_in_object(&mut self, body: &mut Body, owner: Owner, node: &Node, items: &[Node]) {
        let args = items.get(1..).unwrap_or_default();
        match head(items) {
            Head::Empty => self.report(ErrorKind::EmptyList, node.span),
            Head::Invalid(found) => self.report(ErrorKind::InvalidListHead { found }, node.span),
            Head::Keyword(name) => {
                let relation = self.relation(node, name, args);
                body.relations.push(relation);
            }
            Head::Special(Form::On) => body.signals.extend(self.signal(node, args)),
            Head::Special(Form::Tag) => body.tags.extend(self.tag(node, args)),
            Head::Special(Form::Template) if owner.is("Gtk", "BuilderListItemFactory") => {
                self.item_template(body, node, args);
            }
            Head::Special(Form::Margins) => self.margins(body, node, args),
            // only a breakpoint has setters
            Head::Special(Form::Set) if owner.is("Adw", "Breakpoint") => self.set(body, node, args),
            Head::Special(Form::Strings) if owner.is("Gtk", "StringList") => {
                self.strings(body, node, args)
            }
            Head::Special(Form::Styles) => self.styles(body, node, args),
            Head::Special(
                form @ (Form::Using
                | Form::Template
                | Form::Menu
                | Form::Translate
                | Form::Bind
                | Form::Lookup
                | Form::Set
                | Form::Strings),
            ) => {
                self.report(ErrorKind::MisplacedForm(form), node.span);
            }
            Head::Name(name_node, name) => {
                let object = self.object(node, name_node, name, args);
                body.children.push(object);
            }
        }
    }

    fn relation(&mut self, node: &Node, name: &str, args: &[Node]) -> Relation {
        let mut children = Vec::new();
        for child in args {
            match &child.kind {
                NodeKind::List(items) => match head(items) {
                    Head::Name(name_node, name) => {
                        children.push(self.object(child, name_node, name, &items[1..]));
                    }
                    Head::Special(form) => self.report(ErrorKind::MisplacedForm(form), child.span),
                    _ => self.unexpected(Found::List, Place::Relation, child.span),
                },
                _ => self.unexpected(child, Place::Relation, child.span),
            }
        }
        Relation {
            name: name.to_string(),
            children,
            span: node.span,
        }
    }

    fn signal(&mut self, node: &Node, args: &[Node]) -> Option<Signal> {
        let [name, callback, options @ ..] = args else {
            self.report(ErrorKind::MalformedForm(Form::On), node.span);
            return None;
        };
        let (Some(name), Some(callback)) = (name.as_symbol(), callback.as_symbol()) else {
            self.report(ErrorKind::MalformedForm(Form::On), node.span);
            return None;
        };
        let options = self.options(
            Form::On,
            options,
            &[
                ("after", Expected::Boolean),
                ("swapped", Expected::Boolean),
                ("object", Expected::Symbol),
            ],
        )?;
        let object = options
            .value("object")
            .and_then(|node| Some((node.as_symbol()?, node.span)));
        if let Some((id, span)) = object {
            self.refer_to_id(id, span);
        }
        Some(Signal {
            name: name.to_string(),
            callback: callback.to_string(),
            after: options.boolean("after"),
            swapped: options.boolean("swapped"),
            object: object.map(|(id, _)| id.to_string()),
            span: node.span,
        })
    }
}
