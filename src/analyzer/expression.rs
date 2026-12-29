//! Expressions, which GTK evaluates to get a value.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Place};
use crate::model::{Expression, Lookup, TypeName};
use crate::syntax::{Form, THIS_ID};

use super::items::Items;
use super::{Analyzer, Head, head};

impl Analyzer<'_> {
    /// A `lookup` or `try` form. Returns `None` without reporting anything if
    /// `node` is neither; `Some(None)` if it is broken.
    pub(super) fn expression(&mut self, node: &Node) -> Option<Option<Expression>> {
        let NodeKind::List(items) = &node.kind else {
            return None;
        };
        match head(items) {
            Head::Special(Form::Lookup) => Some(self.lookup(node, &items[1..])),
            Head::Special(Form::Try) => Some(self.try_form(node, &items[1..])),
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
                        .symbol_value(step, "as", &mut items)
                        .and_then(|(name, span)| self.existing_type(name, span));
                    if let Some((first, _)) = cast {
                        self.report(
                            ErrorKind::DuplicateOption {
                                form: Form::Lookup,
                                name: ":as".to_string(),
                                first: first.span,
                            },
                            step.span,
                        );
                    }
                    cast = Some((step, source_type));
                }
                Some(property) => {
                    if result == Expression::This && cast.is_none() {
                        self.report(ErrorKind::UntypedThis, start.span);
                    }
                    result = Expression::Lookup(Lookup {
                        property: property.to_string(),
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
        let attempts: Vec<Expression> = args.iter().filter_map(|arg| self.attempt(arg)).collect();
        (attempts.len() == args.len()).then_some(Expression::Try(attempts))
    }

    /// One argument of a `try`: an expression or a fixed value.
    fn attempt(&mut self, node: &Node) -> Option<Expression> {
        if let Some(expression) = self.expression(node) {
            return expression;
        }
        // a symbol would be an id, not a value
        if node.as_symbol().is_none()
            && let Some(text) = self.text(node)
        {
            return text.map(Expression::Constant);
        }
        self.unexpected(node, Place::Try, node.span);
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
