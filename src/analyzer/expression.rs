//! Expressions, which GTK evaluates to get a value.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Expected};
use crate::model::{Expression, Lookup, TypeName};
use crate::syntax::{Form, THIS_ID};

use super::names::{split_property, type_name};
use super::{Analyzer, Head, head};

impl Analyzer<'_> {
    /// An expression, which for now is always a lookup. Returns `None` without
    /// reporting anything if `node` is not one; `Some(None)` if it is broken.
    pub(super) fn expression(&mut self, node: &Node) -> Option<Option<Expression>> {
        match &node.kind {
            NodeKind::List(items) if matches!(head(items), Head::Special(Form::Lookup)) => {
                Some(self.lookup(node, &items[1..]).map(Expression::Lookup))
            }
            _ => None,
        }
    }

    /// `(lookup :property source :as Type)`, where `Type` is the type of the
    /// source.
    fn lookup(&mut self, node: &Node, args: &[Node]) -> Option<Lookup> {
        let [property, source_node, options @ ..] = args else {
            self.report(ErrorKind::MalformedForm(Form::Lookup), node.span);
            return None;
        };
        let Some(property) = property.as_keyword() else {
            self.report(ErrorKind::MalformedForm(Form::Lookup), node.span);
            return None;
        };
        let source = self.lookup_source(node, source_node);
        let options = self.options(Form::Lookup, options, &[("as", Expected::Symbol)])?;
        let source_type = options
            .value("as")
            .and_then(|node| self.existing_type(node));
        if source == Some(Expression::This) && options.is_empty() {
            self.report(ErrorKind::UntypedThis, source_node.span);
        }
        Some(Lookup {
            property: property.to_string(),
            source: Box::new(source?),
            source_type,
            span: node.span,
        })
    }

    /// The source of the lookup `lookup`: an id, `this`, `id.property` or
    /// another lookup.
    ///
    /// `id.property` is a shortcut for `(lookup :property id)`, because most
    /// lookups start from a property of an object, like `template.item`.
    fn lookup_source(&mut self, lookup: &Node, source: &Node) -> Option<Expression> {
        match &source.kind {
            NodeKind::Symbol(name) if name == THIS_ID => return Some(Expression::This),
            NodeKind::Symbol(name) if !name.contains('.') => {
                self.refer_to_id(name, source.span);
                return Some(Expression::Object(name.clone()));
            }
            NodeKind::Symbol(name) => {
                if let Some((id, property)) = split_property(name) {
                    if id == THIS_ID {
                        // the shortcut has no place for the type
                        self.report(ErrorKind::UntypedThis, source.span);
                        return None;
                    }
                    self.refer_to_id(id, source.span);
                    return Some(Expression::Lookup(Lookup {
                        property: property.to_string(),
                        source: Box::new(Expression::Object(id.to_string())),
                        source_type: None,
                        span: source.span,
                    }));
                }
            }
            _ => {
                if let Some(expression) = self.expression(source) {
                    return expression;
                }
            }
        }
        self.report(ErrorKind::MalformedForm(Form::Lookup), lookup.span);
        None
    }

    /// Reads the name of an existing type, reporting it if it is not one.
    fn existing_type(&mut self, node: &Node) -> Option<TypeName> {
        let name = node.as_symbol()?;
        let type_name = type_name(name, node.span);
        match &type_name {
            Some(type_name) => self.need_library_of(type_name),
            None => self.report(
                ErrorKind::InvalidTypeName {
                    name: name.to_string(),
                },
                node.span,
            ),
        }
        type_name
    }
}
