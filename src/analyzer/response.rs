//! `(response ...)`: a button of a dialog.
//!
//! GTK aborts the application if the appearance of a button is wrong, so it
//! is checked here.

use crate::ast::Node;
use crate::error::{ErrorKind, Expected};
use crate::model::{Body, Scalar, ScalarKind, Tag, TagContent};
use crate::suggest;
use crate::syntax::Form;

use super::{Analyzer, attribute};

const APPEARANCES: [&str; 3] = ["default", "suggested", "destructive"];

/// The element that holds the responses of a dialog.
const RESPONSES: &str = "responses";

fn is_label(node: &Node) -> bool {
    node.as_string().is_some() || node.head_symbol() == Some(Form::Translate.name())
}

/// Whether `content` is the response called `id`.
fn is_response(content: &TagContent, id: &str) -> bool {
    let TagContent::Tag(tag) = content else {
        return false;
    };
    tag.attributes.iter().any(|attribute| {
        attribute.name == "id"
            && matches!(&attribute.value.kind, ScalarKind::Symbol(name) if name == id)
    })
}

impl Analyzer<'_> {
    /// `(response delete "Delete" :appearance destructive)` becomes a
    /// `<response>` element. All of a dialog's are in one `<responses>`.
    pub(super) fn response(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let parts = match args {
            [id, label, options @ ..] if is_label(label) => {
                id.as_symbol().map(|name| (id, name, label, options))
            }
            _ => None,
        };
        let Some((id_node, id, label, options)) = parts else {
            self.report(ErrorKind::MalformedForm(Form::Response), node.span);
            return;
        };

        let text = self.text(label).flatten();
        let options = self.options(
            Form::Response,
            options,
            &[
                ("appearance", Expected::Symbol),
                ("enabled", Expected::Boolean),
            ],
        );
        let appearance = options.as_ref().and_then(|o| o.value("appearance"));
        if let Some(value) = appearance
            && let Some(name) = value.as_symbol()
            && !APPEARANCES.contains(&name)
        {
            self.report(
                ErrorKind::UnknownAppearance {
                    name: name.to_string(),
                    suggestion: suggest::closest(name, APPEARANCES),
                },
                value.span,
            );
        }

        let position = body.tags.iter().position(|tag| tag.name == RESPONSES);
        let position = position.unwrap_or_else(|| {
            body.tags.push(Tag {
                name: RESPONSES.to_string(),
                attributes: vec![],
                content: vec![],
                span: node.span,
            });
            body.tags.len() - 1
        });
        let responses = &mut body.tags[position].content;
        if let Some(TagContent::Tag(first)) = responses.iter().find(|r| is_response(r, id)) {
            let id = id.to_string();
            let first = first.span;
            self.report(ErrorKind::DuplicateResponse { id, first }, node.span);
            return;
        }

        let mut attributes = vec![attribute("id", Scalar::symbol(id, id_node.span))];
        for name in ["appearance", "enabled"] {
            let value = options.as_ref().and_then(|options| options.value(name));
            attributes.extend(
                value
                    .and_then(Scalar::from_node)
                    .map(|value| attribute(name, value)),
            );
        }
        responses.push(TagContent::Tag(Tag {
            name: "response".to_string(),
            attributes,
            content: text.map(TagContent::Text).into_iter().collect(),
            span: node.span,
        }));
    }
}
