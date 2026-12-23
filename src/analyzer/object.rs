//! Objects and templates, and the forms directly inside them.

use crate::ast::{Node, NodeKind, Span};
use crate::error::{ErrorKind, Expected, Found, Place};
use crate::model::{Body, Id, Object, Origin, Property, Relation, Signal, Template, TypeName};
use crate::syntax::{Form, TEMPLATE_ID};

use super::items::Items;
use super::{Analyzer, Document, Head, head};

/// A letter or underscore, followed by letters, digits, underscores and any
/// of `extra`.
fn is_name(text: &str, extra: &[char]) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || extra.contains(&c))
}

/// Names the type system of GTK allows, which has no dots.
fn is_application_type(text: &str) -> bool {
    is_name(text, &['+', '-'])
}

/// `Namespace.Class`. GTK does not allow a dot in the name of a type, so a
/// dotted name can only come from a library.
fn is_library_type(text: &str) -> bool {
    text.split_once('.').is_some_and(|(namespace, class)| {
        !namespace.starts_with('_') && is_name(namespace, &[]) && is_name(class, &[])
    })
}

/// Reads the name of an existing type.
fn type_name(text: &str, span: Span) -> Option<TypeName> {
    let (name, origin) = match text.strip_prefix("app/") {
        Some(name) if is_application_type(name) => (name, Origin::App),
        None if is_library_type(text) => (text, Origin::Library),
        _ => return None,
    };
    Some(TypeName {
        name: name.to_string(),
        origin,
        span,
    })
}

/// Reads the name of a template. A plain name defines an application type,
/// and a dotted one, like `Gtk.ListItem`, is an existing library type.
fn template_name(text: &str, span: Span) -> Option<TypeName> {
    let origin = if is_library_type(text) {
        Origin::Library
    } else if is_application_type(text) {
        Origin::App
    } else {
        return None;
    };
    Some(TypeName {
        name: text.to_string(),
        origin,
        span,
    })
}

/// Stands in for a name that was reported as invalid, so that the problems
/// inside the form are found in the same run. It never leaves the analyzer,
/// because there is no model when there are errors.
fn invalid_name(text: &str, span: Span) -> TypeName {
    TypeName {
        name: text.to_string(),
        origin: Origin::App,
        span,
    }
}

/// What is inside an object or a template, while it is being read.
#[derive(Default)]
struct Contents {
    body: Body,
    extends: Option<TypeName>,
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
        Object {
            type_name,
            body: self.contents(args, false).body,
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
        let contents = self.contents(rest, true);
        Some(Template {
            name,
            extends: contents.extends,
            body: contents.body,
            span: node.span,
        })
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

    fn contents(&mut self, args: &[Node], in_template: bool) -> Contents {
        let mut contents = Contents::default();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            match &item.kind {
                NodeKind::Keyword(name) if name == "id" => {
                    if let Some((id, span)) = self.symbol_value(item, name, &mut items) {
                        self.set_id(&mut contents.body, id, span, item);
                    }
                }
                NodeKind::Keyword(name) if in_template && name == "extends" => {
                    if let Some((parent, span)) = self.symbol_value(item, name, &mut items) {
                        match type_name(parent, span) {
                            Some(parent) => contents.extends = Some(parent),
                            None => self.report(
                                ErrorKind::InvalidTypeName {
                                    name: parent.to_string(),
                                },
                                span,
                            ),
                        }
                    }
                }
                NodeKind::Keyword(name) => {
                    if let Some(property) = self.property(item, name, &mut items) {
                        self.add_property(&mut contents.body, property);
                    }
                }
                NodeKind::List(list) => self.list_in_object(&mut contents.body, item, list),
                NodeKind::Map(_) => self.report(ErrorKind::MapNotSupported, item.span),
                _ => self.unexpected(item, Place::Object, item.span),
            }
        }
        contents
    }

    /// Takes the value of a keyword that needs a symbol.
    fn symbol_value<'n>(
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

    fn set_id(&mut self, body: &mut Body, id: &str, span: Span, key: &Node) {
        if let Some(existing) = &body.id {
            self.report(
                ErrorKind::DuplicateProperty {
                    name: "id".to_string(),
                    first: existing.span,
                    from: None,
                    first_from: None,
                },
                key.span,
            );
        } else if id == TEMPLATE_ID {
            self.report(ErrorKind::ReservedId, span);
        } else {
            self.define_id(id, span);
            body.id = Some(Id {
                name: id.to_string(),
                span,
            });
        }
    }

    fn property(&mut self, key: &Node, name: &str, items: &mut Items) -> Option<Property> {
        let value_node = self.value_of(key, name, items)?;
        Some(Property {
            name: name.to_string(),
            value: self.value(value_node)?,
            from: None,
            name_span: key.span,
            span: key.span.to(value_node.span),
        })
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

    fn list_in_object(&mut self, body: &mut Body, node: &Node, items: &[Node]) {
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
            Head::Special(Form::Template) => {
                body.templates.extend(self.nested_template(node, args));
            }
            Head::Special(Form::Margins) => self.margins(body, node, args),
            Head::Special(Form::Setters) => self.setters(body, node, args),
            Head::Special(Form::Styles) => self.styles(body, node, args),
            Head::Special(form @ (Form::Using | Form::Menu | Form::Translate | Form::Bind)) => {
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
