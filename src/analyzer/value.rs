//! The values of properties.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Expected, Found, Place};
use crate::model::{Binding, Expression, Scalar, Text, Translatable, Value};
use crate::syntax::Form;

use super::names::split_property;
use super::{Analyzer, Head, head};

impl Analyzer<'_> {
    pub(super) fn value(&mut self, node: &Node) -> Option<Value> {
        match &node.kind {
            NodeKind::String(_)
            | NodeKind::Integer(_)
            | NodeKind::Float(_)
            | NodeKind::Boolean(_)
            | NodeKind::Symbol(_) => Scalar::from_node(node).map(|s| Value::Text(Text::Scalar(s))),
            NodeKind::Nil => Some(Value::Nil(node.span)),
            NodeKind::Vector(items) => Some(Value::Vector {
                items: items.iter().filter_map(|item| self.value(item)).collect(),
                span: node.span,
            }),
            NodeKind::Map(_) => {
                self.report(ErrorKind::MapNotSupported, node.span);
                None
            }
            NodeKind::Keyword(_) => {
                self.unexpected(node, Place::Value, node.span);
                None
            }
            NodeKind::List(items) => self.list_value(node, items),
        }
    }

    fn list_value(&mut self, node: &Node, items: &[Node]) -> Option<Value> {
        match head(items) {
            Head::Empty => self.report(ErrorKind::EmptyList, node.span),
            Head::Invalid(found) => self.report(ErrorKind::InvalidListHead { found }, node.span),
            Head::Keyword(_) => self.unexpected(Found::Relation, Place::Value, node.span),
            Head::Special(Form::Translate) => {
                return self
                    .translatable(node, &items[1..])
                    .map(|t| Value::Text(Text::Translatable(t)));
            }
            Head::Special(Form::Bind) => {
                return self.bind(node, &items[1..]);
            }
            Head::Special(Form::Menu) => return Some(Value::Menu(self.menu(node, &items[1..]))),
            Head::Special(form) => self.report(ErrorKind::MisplacedForm(form), node.span),
            Head::Name(name_node, name) => {
                let object = self.object(node, name_node, name, &items[1..]);
                return Some(Value::Object(Box::new(object)));
            }
        }
        None
    }

    /// A scalar or a `(_ "text")` form. Returns `None` without reporting
    /// anything if `node` is neither; `Some(None)` if it is a broken `_`.
    pub(super) fn text(&mut self, node: &Node) -> Option<Option<Text>> {
        if let Some(scalar) = Scalar::from_node(node) {
            return Some(Some(Text::Scalar(scalar)));
        }
        match &node.kind {
            NodeKind::List(items) if matches!(head(items), Head::Special(Form::Translate)) => {
                Some(self.translatable(node, &items[1..]).map(Text::Translatable))
            }
            _ => None,
        }
    }

    fn translatable(&mut self, node: &Node, args: &[Node]) -> Option<Translatable> {
        let Some((text, options)) = args
            .split_first()
            .and_then(|(first, rest)| Some((first.as_string()?, rest)))
        else {
            self.report(ErrorKind::MalformedForm(Form::Translate), node.span);
            return None;
        };
        let options = self.options(
            Form::Translate,
            options,
            &[
                ("context", Expected::String),
                ("comments", Expected::String),
            ],
        )?;
        Some(Translatable {
            text: text.to_string(),
            context: options.string("context"),
            comments: options.string("comments"),
            span: node.span,
        })
    }

    /// `(bind source.property)`, with options, or `(bind (lookup ...))`.
    fn bind(&mut self, node: &Node, args: &[Node]) -> Option<Value> {
        let Some((target, options)) = args.split_first() else {
            self.report(ErrorKind::MalformedForm(Form::Bind), node.span);
            return None;
        };
        if let NodeKind::List(items) = &target.kind
            && let Head::Special(Form::Lookup) = head(items)
        {
            if let (Some(first), Some(last)) = (options.first(), options.last()) {
                self.report(ErrorKind::OptionsOnExpression, first.span.to(last.span));
            }
            let lookup = self.lookup(target, &items[1..])?;
            return Some(Value::ExpressionBinding(Expression::Lookup(lookup)));
        }
        self.binding(node, target, options).map(Value::Binding)
    }

    fn binding(&mut self, node: &Node, target: &Node, options: &[Node]) -> Option<Binding> {
        let Some((source, property)) = target.as_symbol().and_then(split_property) else {
            self.report(ErrorKind::MalformedForm(Form::Bind), node.span);
            return None;
        };
        self.refer_to_id(source, target.span);
        let options = self.options(
            Form::Bind,
            options,
            &[
                ("sync-create", Expected::Boolean),
                ("inverted", Expected::Boolean),
                ("bidirectional", Expected::Boolean),
            ],
        )?;
        Some(Binding {
            source: source.to_string(),
            property: property.to_string(),
            sync_create: options.boolean("sync-create").unwrap_or(true),
            inverted: options.boolean("inverted").unwrap_or(false),
            bidirectional: options.boolean("bidirectional").unwrap_or(false),
            span: node.span,
        })
    }
}
