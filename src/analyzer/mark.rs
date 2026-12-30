//! `(mark ...)`: a mark on a scale.
//!
//! GTK does not load the file at all if the position of a mark is wrong, so
//! it is checked here.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Expected};
use crate::model::{Body, Scalar, Tag, TagContent};
use crate::syntax::Form;

use super::{Analyzer, attribute, is_label, shared_tag, unknown_choice};

const POSITIONS: [&str; 4] = ["top", "bottom", "left", "right"];

fn is_number(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Integer(_) | NodeKind::Float(_))
}

impl Analyzer<'_> {
    /// `(mark 0 "Origin" :position top)` becomes a `<mark>` element. All of a
    /// scale's are in one `<marks>`.
    pub(super) fn mark(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        let (value, label, options) = match args {
            [value, label, options @ ..] if is_label(label) => (value, Some(label), options),
            [value, options @ ..] => (value, None, options),
            [] => (node, None, args),
        };
        let Some(number) = Scalar::from_node(value).filter(|_| is_number(value)) else {
            self.report(ErrorKind::MalformedForm(Form::Mark), node.span);
            return;
        };

        let text = label.and_then(|label| self.text(label).flatten());
        let options = self.options(Form::Mark, options, &[("position", Expected::Symbol)]);
        let position = options.as_ref().and_then(|o| o.value("position"));
        if let Some(value) = position
            && let Some((name, suggestion)) = unknown_choice(value, &POSITIONS)
        {
            let kind = ErrorKind::UnknownPosition { name, suggestion };
            self.report(kind, value.span);
        }

        let mut attributes = vec![attribute("value", number)];
        attributes.extend(
            position
                .and_then(Scalar::from_node)
                .map(|position| attribute("position", position)),
        );
        shared_tag(body, "marks", node.span).push(TagContent::Tag(Tag {
            name: "mark".to_string(),
            attributes,
            content: text.map(TagContent::Text).into_iter().collect(),
            span: node.span,
        }));
    }
}
