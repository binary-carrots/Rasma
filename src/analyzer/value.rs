//! The values of properties.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Expected, Found, Place};
use crate::model::{Binding, Scalar, Text, Translatable, Value};
use crate::syntax::Form;

use super::items::Items;
use super::{Analyzer, Head, head};

const BIND_OPTIONS: [(&str, Expected); 3] = [
    ("sync-create", Expected::Boolean),
    ("inverted", Expected::Boolean),
    ("bidirectional", Expected::Boolean),
];

/// The first of `options` that looks like a step of a lookup instead: `:as`, or
/// an unknown name without a value.
fn second_step(options: &[Node]) -> Option<&Node> {
    let mut items = Items::new(options);
    while let Some(key) = items.next() {
        let value = items.next_value();
        let name = key.as_keyword()?;
        let is_option = BIND_OPTIONS.iter().any(|(option, _)| *option == name);
        if name == "as" || (!is_option && value.is_none()) {
            return Some(key);
        }
    }
    None
}

impl Analyzer<'_> {
    pub(super) fn value(&mut self, node: &Node) -> Option<Value> {
        match &node.kind {
            NodeKind::String(_)
            | NodeKind::Integer(_)
            | NodeKind::Float(_)
            | NodeKind::Boolean(_)
            | NodeKind::Symbol(_) => Scalar::from_node(node).map(|s| Value::Text(Text::Scalar(s))),
            NodeKind::Nil => {
                self.report(ErrorKind::NilValue, node.span);
                None
            }
            NodeKind::Vector(items) => Some(self.vector(node, items)),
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

    /// `["title-1" "dim-label"]`. A vector becomes the text of one property, so
    /// it only holds plain values, and they cannot be translated.
    fn vector(&mut self, node: &Node, items: &[Node]) -> Value {
        let mut values = Vec::new();
        for item in items {
            if let Some(value) = Scalar::from_node(item) {
                values.push(value);
                continue;
            }
            match &item.kind {
                NodeKind::Nil => self.report(ErrorKind::NilValue, item.span),
                NodeKind::Map(_) => self.report(ErrorKind::MapNotSupported, item.span),
                NodeKind::List(_) if item.head_symbol() == Some(Form::Translate.name()) => {
                    self.report(ErrorKind::TranslationInVector, item.span);
                }
                _ => self.unexpected(item, Place::Vector, item.span),
            }
        }
        Value::Vector {
            items: values,
            span: node.span,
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

    /// `(bind object :property)`, with options, or `(bind (lookup ...))`.
    fn bind(&mut self, node: &Node, args: &[Node]) -> Option<Value> {
        if let Some((first, options)) = args.split_first()
            && let Some(expression) = self.expression(first)
        {
            if let (Some(first), Some(last)) = (options.first(), options.last()) {
                self.report(ErrorKind::OptionsOnExpression, first.span.to(last.span));
            }
            return expression.map(Value::ExpressionBinding);
        }
        self.binding(node, args).map(Value::Binding)
    }

    fn binding(&mut self, node: &Node, args: &[Node]) -> Option<Binding> {
        if let Some(first) = args.first()
            && let Some(name) = first.as_symbol()
            && self.reject_dotted(name, first.span)
        {
            return None;
        }
        let [source_node, property_node, options @ ..] = args else {
            self.report(ErrorKind::MalformedForm(Form::Bind), node.span);
            return None;
        };
        let (Some(source), Some(property)) = (source_node.as_symbol(), property_node.as_keyword())
        else {
            self.report(ErrorKind::MalformedForm(Form::Bind), node.span);
            return None;
        };
        self.refer_to_id(source, source_node.span);
        if let Some(step) = second_step(options) {
            self.report(ErrorKind::ChainInBinding, step.span);
            return None;
        }
        let options = self.options(Form::Bind, options, &BIND_OPTIONS)?;
        Some(Binding {
            source: source.to_string(),
            property: property.to_string(),
            property_span: property_node.span,
            sync_create: options.boolean("sync-create").unwrap_or(true),
            inverted: options.boolean("inverted").unwrap_or(false),
            bidirectional: options.boolean("bidirectional").unwrap_or(false),
            span: node.span,
        })
    }
}
