//! Walking through the arguments of a form.

use crate::ast::Node;

/// The arguments that have not been looked at yet.
pub struct Items<'a>(&'a [Node]);

impl<'a> Items<'a> {
    pub fn new(items: &'a [Node]) -> Items<'a> {
        Items(items)
    }

    /// Takes the next item if it can be the value of a keyword, which is
    /// anything but another keyword.
    pub fn next_value(&mut self) -> Option<&'a Node> {
        let (first, rest) = self.0.split_first()?;
        if first.is_keyword() {
            return None;
        }
        self.0 = rest;
        Some(first)
    }
}

impl<'a> Iterator for Items<'a> {
    type Item = &'a Node;

    fn next(&mut self) -> Option<&'a Node> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first)
    }
}
