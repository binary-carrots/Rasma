//! The syntax tree the reader produces.

use std::fmt::{self, Write};

use crate::edn;

/// A place in the source. `offset` counts bytes, so it can be used to slice
/// the source. `line` and `column` start at 1, and `column` counts
/// characters: an emoji is several bytes but one column. A tab is one column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}

impl Position {
    pub const START: Position = Position {
        offset: 0,
        line: 1,
        column: 1,
    };
}

/// A range of the source. `end` is the position just after the last character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: Position,
    pub end: Position,
}

impl Span {
    /// The span from the start of `self` to the end of `other`.
    pub fn to(self, other: Span) -> Span {
        Span {
            start: self.start,
            end: other.end,
        }
    }

    /// The piece of `source` this span covers.
    pub fn text(self, source: &str) -> &str {
        &source[self.start.offset..self.end.offset]
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Span { start, end } = self;
        write!(
            f,
            "[{}:{}-{}:{}]",
            start.line, start.column, end.line, end.column
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub kind: NodeKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Nil,
    Symbol(String),
    /// The name of a keyword, without the colon.
    Keyword(String),
    List(Vec<Node>),
    Vector(Vec<Node>),
    /// The entries, in the order they were written.
    Map(Vec<(Node, Node)>),
}

impl Node {
    pub fn as_symbol(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Symbol(name) => Some(name),
            _ => None,
        }
    }

    pub fn as_keyword(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Keyword(name) => Some(name),
            _ => None,
        }
    }

    pub fn as_string(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_boolean(&self) -> Option<bool> {
        match self.kind {
            NodeKind::Boolean(value) => Some(value),
            _ => None,
        }
    }

    /// The symbol a list starts with, if this is such a list.
    pub fn head_symbol(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::List(items) => items.first()?.as_symbol(),
            _ => None,
        }
    }

    pub fn is_keyword(&self) -> bool {
        self.as_keyword().is_some()
    }
}

/// The node and its children as indented text, one node per line, with the
/// span of each. Meant for debugging.
pub fn format_tree(node: &Node) -> String {
    let mut out = String::new();
    write_tree(&mut out, node, 0);
    out.truncate(out.trim_end_matches('\n').len());
    out
}

fn write_tree(out: &mut String, node: &Node, depth: usize) {
    let (label, children): (String, Vec<&Node>) = match &node.kind {
        NodeKind::String(text) => (format!("string {}", edn::quote(text)), vec![]),
        NodeKind::Integer(value) => (format!("integer {value}"), vec![]),
        NodeKind::Float(value) => (format!("float {value:?}"), vec![]),
        NodeKind::Boolean(value) => (format!("boolean {value}"), vec![]),
        NodeKind::Nil => ("nil nil".to_string(), vec![]),
        NodeKind::Symbol(name) => (format!("symbol {name}"), vec![]),
        NodeKind::Keyword(name) => (format!("keyword :{name}"), vec![]),
        NodeKind::List(children) => ("list".to_string(), children.iter().collect()),
        NodeKind::Vector(children) => ("vector".to_string(), children.iter().collect()),
        NodeKind::Map(entries) => (
            "map".to_string(),
            entries
                .iter()
                .flat_map(|(key, value)| [key, value])
                .collect(),
        ),
    };
    let indent = "  ".repeat(depth);
    writeln!(out, "{indent}{label} {}", node.span).expect("writing to a string cannot fail");
    for child in children {
        write_tree(out, child, depth + 1);
    }
}
