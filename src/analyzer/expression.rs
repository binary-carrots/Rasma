//! Expressions, which GTK evaluates to get a value.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Expected, Place};
use crate::model::{Closure, Expression, Lookup, ReturnType, Text, TypeName};
use crate::syntax::{BasicType, Form, THIS_ID};

use super::items::Items;
use super::names::type_name;
use super::{Analyzer, Head, head};

impl Analyzer<'_> {
    /// A `lookup`, `try` or `closure` form. Returns `None` without reporting
    /// anything if `node` is none of them; `Some(None)` if it is broken, or
    /// a misspelt form.
    pub(super) fn expression(&mut self, node: &Node) -> Option<Option<Expression>> {
        let NodeKind::List(items) = &node.kind else {
            return None;
        };
        match head(items) {
            Head::Special(Form::Lookup) => Some(self.lookup(node, &items[1..])),
            Head::Special(Form::Try) => Some(self.try_form(node, &items[1..])),
            Head::Special(Form::Closure) => Some(self.closure(node, &items[1..])),
            Head::Name(..) if self.reject_misspelt_form(items) => Some(None),
            _ => None,
        }
    }

    /// `(lookup start :property :as Type :property)`. Each property is read
    /// from what the steps before it lead to, and `:as` says what type that
    /// is.
    fn lookup(&mut self, node: &Node, args: &[Node]) -> Option<Expression> {
        let errors_before = self.errors.len();
        let [start, steps @ ..] = args else {
            self.report(ErrorKind::MalformedForm(Form::Lookup), node.span);
            return None;
        };
        let mut result = self.start(node, start)?;
        if steps.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Lookup), node.span);
        }

        // the `:as` that the next property will use
        let mut cast: Option<(&Node, Option<TypeName>)> = None;
        let mut items = Items::new(steps);
        while let Some(step) = items.next() {
            match step.as_keyword() {
                Some("as") => {
                    let source_type = self
                        .symbol_value(step, "as", Expected::Type, &mut items)
                        .and_then(|(name, span)| self.existing_type(name, span));
                    if let Some((first, _)) = cast {
                        self.report(ErrorKind::ConsecutiveTypes { first: first.span }, step.span);
                    }
                    cast = Some((step, source_type));
                }
                Some(property) => {
                    if result == Expression::This && cast.is_none() {
                        self.report(ErrorKind::UntypedThis, start.span);
                    }
                    result = Expression::Lookup(Lookup {
                        property: property.to_string(),
                        property_span: step.span,
                        source: Box::new(result),
                        source_type: cast.take().and_then(|(_, source_type)| source_type),
                        span: start.span.to(step.span),
                    });
                }
                None => self.unexpected(step, Place::Lookup, step.span),
            }
        }
        // a broken step may be the reason that nothing follows
        if let Some((step, _)) = cast
            && self.errors.len() == errors_before
        {
            self.report(ErrorKind::TypeWithoutProperty, step.span);
        }
        (self.errors.len() == errors_before).then_some(result)
    }

    /// `(try first second ...)`, the value of the first expression that has
    /// one. A fixed value always has one, so it is a good last choice.
    fn try_form(&mut self, node: &Node, args: &[Node]) -> Option<Expression> {
        if args.len() < 2 {
            self.report(ErrorKind::MalformedForm(Form::Try), node.span);
            return None;
        }
        self.arguments(args, Place::Try).map(Expression::Try)
    }

    /// `(closure function argument ... :returns Type)`.
    fn closure(&mut self, node: &Node, args: &[Node]) -> Option<Expression> {
        let Some((function, rest)) = args
            .split_first()
            .and_then(|(first, rest)| Some((first.as_symbol()?, rest)))
        else {
            self.report(ErrorKind::MalformedForm(Form::Closure), node.span);
            return None;
        };
        let options_start = rest.iter().position(Node::is_keyword);
        let (arguments, options) = rest.split_at(options_start.unwrap_or(rest.len()));

        let arguments = self.arguments(arguments, Place::Closure);
        let options = self.options(Form::Closure, options, &[("returns", Expected::Type)])?;
        let Some(returns) = options.value("returns") else {
            self.report(ErrorKind::MissingReturnType, node.span);
            return None;
        };
        let returns = self.return_type(returns);
        Some(Expression::Closure(Closure {
            function: function.to_string(),
            arguments: arguments?,
            returns: returns?,
            span: node.span,
        }))
    }

    /// The type a closure returns, which unlike the type of an object can be a
    /// basic one.
    fn return_type(&mut self, node: &Node) -> Option<ReturnType> {
        let name = node.as_symbol()?;
        if let Some(basic) = BasicType::from_name(name) {
            return Some(ReturnType::Basic(basic));
        }
        let Some(class) = type_name(name, node.span) else {
            let name = name.to_string();
            self.report(ErrorKind::InvalidReturnType { name }, node.span);
            return None;
        };
        self.need_library_of(&class);
        Some(ReturnType::Class(class))
    }

    /// The arguments of a `try` or a `closure`, or `None` if any is broken.
    fn arguments(&mut self, args: &[Node], place: Place) -> Option<Vec<Expression>> {
        let arguments: Vec<Expression> = args
            .iter()
            .filter_map(|arg| self.argument(arg, place))
            .collect();
        (arguments.len() == args.len()).then_some(arguments)
    }

    /// One argument: an expression or a fixed value.
    fn argument(&mut self, node: &Node, place: Place) -> Option<Expression> {
        if let Some(expression) = self.expression(node) {
            return expression;
        }
        // a symbol would be an id, not a value
        if node.as_symbol().is_none()
            && let Some(text) = self.text(node)
        {
            let text = text?;
            if let Text::Scalar(scalar) = &text
                && !self.fits_int32(scalar, false)
            {
                return None;
            }
            return Some(Expression::Constant(text));
        }
        self.unexpected(node, place, node.span);
        None
    }

    /// What a lookup starts from: an id, `this` or another expression.
    fn start(&mut self, lookup: &Node, start: &Node) -> Option<Expression> {
        if let Some(expression) = self.expression(start) {
            return expression;
        }
        let Some(name) = start.as_symbol() else {
            self.report(ErrorKind::MalformedForm(Form::Lookup), lookup.span);
            return None;
        };
        if name == THIS_ID {
            return Some(Expression::This);
        }
        if self.reject_dotted(name, start.span) {
            return None;
        }
        self.refer_to_id(name, start.span);
        Some(Expression::Object(name.to_string()))
    }
}
