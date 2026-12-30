//! Action targets: the value a button or a menu item sends to its action.
//!
//! GTK needs the type of the value as well, and it is written differently on
//! a widget and in a menu. So a target is kept apart from other text in the
//! model.

use crate::ast::Node;
use crate::error::{ErrorKind, Expected};
use crate::model::{Attribute, Scalar, ScalarKind, Text};

use super::Analyzer;
use super::items::Items;

/// The property of a widget that holds a target. In a menu item it is called
/// `target`.
pub const TARGET_PROPERTY: &str = "action-target";

impl Analyzer<'_> {
    /// Reads the target `node`, the value of `keyword`.
    pub(super) fn target(&mut self, keyword: &str, node: &Node) -> Option<Text> {
        if !Expected::Target.accepts(node) {
            self.wrong_value(keyword, Expected::Target, node);
            return None;
        }
        let value = Scalar::from_node(node)?;
        if let ScalarKind::Integer(number) = value.kind
            && i32::try_from(number).is_err()
        {
            self.report(ErrorKind::TargetOutOfRange, node.span);
            return None;
        }
        Some(Text::Target(value))
    }

    /// Reads the target `key` of a menu item or a `set` form, taking its value
    /// from the front of `items`.
    pub(super) fn target_attribute(
        &mut self,
        key: &Node,
        name: &str,
        items: &mut Items,
    ) -> Option<Attribute<Text>> {
        let value_node = self.value_of(key, name, Some(Expected::Target), items)?;
        Some(Attribute {
            name: name.to_string(),
            value: self.target(name, value_node)?,
            name_span: key.span,
            span: key.span.to(value_node.span),
        })
    }
}
