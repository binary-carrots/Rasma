//! The ids that a document defines, and the places that refer to them.

use std::collections::BTreeMap;

use crate::ast::Span;
use crate::error::{Error, ErrorKind};
use crate::model::{Id, ScalarKind, Text};
use crate::suggest;
use crate::syntax::{TEMPLATE_ID, THIS_ID};

use super::Analyzer;

/// A set of ids. The file is one document; so is each nested template.
#[derive(Default)]
pub struct Document {
    ids: BTreeMap<String, Span>,
    references: Vec<(String, Span)>,
    pub is_template: bool,
}

impl Document {
    pub fn template() -> Document {
        Document {
            is_template: true,
            ..Document::default()
        }
    }
}

impl Analyzer<'_> {
    fn define_id(&mut self, id: &str, span: Span) {
        let ids = &mut self.documents[self.current].ids;
        if let Some(&first) = ids.get(id) {
            let id = id.to_string();
            self.report(ErrorKind::DuplicateId { id, first }, span);
        } else {
            ids.insert(id.to_string(), span);
        }
    }

    pub(super) fn refer_to_id(&mut self, id: &str, span: Span) {
        self.documents[self.current]
            .references
            .push((id.to_string(), span));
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

    /// A symbol as the value of a property that holds a menu is an id.
    pub(super) fn refer_to_menu(&mut self, property: &str, value: &Text) {
        if matches!(property, "menu-model" | "extra-menu")
            && let Text::Scalar(value) = value
            && let ScalarKind::Symbol(id) = &value.kind
        {
            self.refer_to_id(id, value.span);
        }
    }

    /// Checks that the ids that are used have been defined.
    pub(super) fn check_references(&mut self) {
        for document in &self.documents {
            let known = || {
                let template = document.is_template.then_some(TEMPLATE_ID);
                document.ids.keys().map(String::as_str).chain(template)
            };
            for (name, span) in &document.references {
                if !known().any(|id| id == name) {
                    self.errors.push(Error {
                        kind: ErrorKind::UnknownId {
                            name: name.clone(),
                            suggestion: suggest::closest(name, known()).map(str::to_string),
                        },
                        span: *span,
                    });
                }
            }
        }
    }
}
