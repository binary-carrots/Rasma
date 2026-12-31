//! Reading the `:keyword value` options of a form, so that every form reports
//! option problems in the same way.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Expected, Place};
use crate::model::Scalar;
use crate::suggest;
use crate::syntax::Form;

use super::Analyzer;
use super::items::Items;

impl Expected {
    pub(super) fn accepts(self, node: &Node) -> bool {
        let is_scalar = || Scalar::from_node(node).is_some();
        match self {
            Expected::Symbol | Expected::Type => matches!(node.kind, NodeKind::Symbol(_)),
            Expected::String => matches!(node.kind, NodeKind::String(_)),
            Expected::Boolean => matches!(node.kind, NodeKind::Boolean(_)),
            Expected::Integer => matches!(node.kind, NodeKind::Integer(_)),
            Expected::Amount => match node.kind {
                NodeKind::Integer(value) => value >= 0,
                NodeKind::Float(value) => value >= 0.0,
                _ => false,
            },
            Expected::Scalar => is_scalar(),
            Expected::Target => is_scalar() && !matches!(node.kind, NodeKind::Symbol(_)),
            Expected::Text => is_scalar() || node.head_symbol() == Some(Form::Translate.name()),
        }
    }
}

/// The options a form allows, with the kind of value each one needs.
pub type Spec = [(&'static str, Expected)];

/// An option as it was written.
#[derive(Clone, Copy)]
pub struct Given<'n> {
    pub name: &'static str,
    pub key: &'n Node,
    pub value: &'n Node,
}

pub struct Options<'n>(Vec<Given<'n>>);

impl<'n> Options<'n> {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<Given<'n>> {
        self.0.iter().find(|option| option.name == name).copied()
    }

    pub fn value(&self, name: &str) -> Option<&'n Node> {
        self.get(name).map(|option| option.value)
    }

    pub fn string(&self, name: &str) -> Option<String> {
        self.value(name)?.as_string().map(str::to_string)
    }

    pub fn boolean(&self, name: &str) -> Option<bool> {
        self.value(name)?.as_boolean()
    }
}

impl Analyzer<'_> {
    /// Reads `args` as options. Returns `None` if anything was wrong.
    pub(super) fn options<'n>(
        &mut self,
        form: Form,
        args: &'n [Node],
        spec: &Spec,
    ) -> Option<Options<'n>> {
        let errors_before = self.errors.len();
        let mut options = Options(Vec::new());
        let mut items = Items::new(args);
        while let Some(key) = items.next() {
            let Some(name) = key.as_keyword() else {
                self.unexpected(key, Place::Options(form), key.span);
                continue;
            };
            let Some(&(name, expected)) = spec.iter().find(|(allowed, _)| *allowed == name) else {
                self.unknown_option(form, name, key, spec);
                items.next_value();
                continue;
            };
            let Some(value) = self.value_of(key, name, Some(expected), &mut items) else {
                continue;
            };
            if !expected.accepts(value) {
                self.wrong_value(name, expected, value);
            } else if let Some(first) = options.get(name) {
                self.report(
                    ErrorKind::DuplicateOption {
                        form,
                        name: format!(":{name}"),
                        first: first.key.span,
                    },
                    key.span,
                );
            } else {
                options.0.push(Given { name, key, value });
            }
        }
        (self.errors.len() == errors_before).then_some(options)
    }

    fn unknown_option(&mut self, form: Form, name: &str, key: &Node, spec: &Spec) {
        let mut allowed: Vec<&'static str> = spec.iter().map(|(name, _)| *name).collect();
        allowed.sort_unstable();
        self.report(
            ErrorKind::UnknownOption {
                form,
                option: name.to_string(),
                suggestion: suggest::closest(name, allowed.iter().copied()),
                allowed,
            },
            key.span,
        );
    }
}
