//! Errors are data. An [`Error`] says what went wrong and where, and nothing
//! here knows how it should be worded: that is the job of [`crate::render`].
//!
//! The reader stops at its first error. The analyzer collects all of them.

use crate::ast::{Node, NodeKind, Span};
use crate::syntax::{Collection, Form, Unsupported};

#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub kind: ErrorKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ErrorKind {
    // Reader errors
    InvalidKeyword(KeywordProblem),
    IntegerOutOfRange,
    FloatOutOfRange(FloatProblem),
    UnclosedString,
    InvalidEscape {
        character: char,
    },
    UnclosedCollection {
        collection: Collection,
        /// The collection that is probably missing its closer, which can be a
        /// different one: a missing closer takes the next one that comes.
        suspect: Option<Suspect>,
    },
    UnexpectedCloser {
        character: char,
    },
    MismatchedCloser {
        collection: Collection,
        opener: Span,
        found: char,
    },
    OddMap {
        count: usize,
    },
    UnsupportedSyntax(Unsupported),

    // Analyzer errors
    MalformedForm(Form),
    EmptyMenuItem,
    MisplacedForm(Form),
    UnexpectedForm {
        found: Found,
        place: Place,
    },
    EmptyList,
    InvalidListHead {
        found: Found,
    },
    MissingValue {
        keyword: String,
    },
    WrongValueType {
        keyword: String,
        expected: Expected,
        found: Found,
    },
    UnknownOption {
        form: Form,
        option: String,
        allowed: Vec<&'static str>,
        suggestion: Option<&'static str>,
    },
    MapNotSupported,
    DuplicateId {
        id: String,
        first: Span,
    },
    /// `template` was used as an id.
    ReservedId,
    /// `from` and `first_from` are the shorthand forms the properties came
    /// from, if they were not written out.
    DuplicateProperty {
        name: String,
        first: Span,
        from: Option<Form>,
        first_from: Option<Form>,
    },
    /// `name` is written as it is in the source, with the colon if it has one.
    DuplicateOption {
        form: Form,
        name: String,
        first: Span,
    },
    DuplicateAttribute {
        name: String,
        first: Span,
        owner: AttributeOwner,
    },
    InvalidTagName {
        name: String,
    },
    MultipleTemplates {
        first: Span,
    },
    InvalidTypeName {
        name: String,
    },
    InvalidTemplateName {
        name: String,
    },
    MissingUsing {
        library: &'static str,
    },
    UnknownId {
        name: String,
        suggestion: Option<String>,
    },
}

impl ErrorKind {
    /// A short, stable name for the kind of error, for tests and tools.
    pub fn code(&self) -> &'static str {
        match self {
            ErrorKind::InvalidKeyword(_) => "invalid-keyword",
            ErrorKind::IntegerOutOfRange => "integer-out-of-range",
            ErrorKind::FloatOutOfRange(_) => "float-out-of-range",
            ErrorKind::UnclosedString => "unclosed-string",
            ErrorKind::InvalidEscape { .. } => "invalid-escape",
            ErrorKind::UnclosedCollection { .. } => "unclosed-collection",
            ErrorKind::UnexpectedCloser { .. } => "unexpected-closer",
            ErrorKind::MismatchedCloser { .. } => "mismatched-closer",
            ErrorKind::OddMap { .. } => "odd-map",
            ErrorKind::UnsupportedSyntax(_) => "unsupported-syntax",
            ErrorKind::MalformedForm(_) => "malformed-form",
            ErrorKind::EmptyMenuItem => "empty-menu-item",
            ErrorKind::MisplacedForm(_) => "misplaced-form",
            ErrorKind::UnexpectedForm { .. } => "unexpected-form",
            ErrorKind::EmptyList => "empty-list",
            ErrorKind::InvalidListHead { .. } => "invalid-list-head",
            ErrorKind::MissingValue { .. } => "missing-value",
            ErrorKind::WrongValueType { .. } => "wrong-value-type",
            ErrorKind::UnknownOption { .. } => "unknown-option",
            ErrorKind::MapNotSupported => "map-not-supported",
            ErrorKind::DuplicateId { .. } => "duplicate-id",
            ErrorKind::ReservedId => "reserved-id",
            ErrorKind::DuplicateProperty { .. } => "duplicate-property",
            ErrorKind::DuplicateOption { .. } => "duplicate-option",
            ErrorKind::DuplicateAttribute { .. } => "duplicate-attribute",
            ErrorKind::InvalidTagName { .. } => "invalid-tag-name",
            ErrorKind::MultipleTemplates { .. } => "multiple-templates",
            ErrorKind::InvalidTypeName { .. } => "invalid-type-name",
            ErrorKind::InvalidTemplateName { .. } => "invalid-template-name",
            ErrorKind::MissingUsing { .. } => "missing-using",
            ErrorKind::UnknownId { .. } => "unknown-id",
        }
    }
}

/// A collection that, going by the indentation, should have ended earlier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suspect {
    pub collection: Collection,
    pub opener: Span,
    /// The line it should probably have ended on.
    pub last_line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeywordProblem {
    Empty,
    DoubleColon,
    BadStart(char),
    BadCharacter(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatProblem {
    TooLarge,
    /// Not zero, but so small that it would be rounded to zero.
    TooSmall,
}

/// What was found where something else was expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    String,
    Integer,
    Float,
    Boolean,
    Nil,
    Symbol,
    Keyword,
    List,
    Vector,
    Map,
    /// A list that starts with a keyword.
    Relation,
}

impl From<&Node> for Found {
    fn from(node: &Node) -> Found {
        match node.kind {
            NodeKind::String(_) => Found::String,
            NodeKind::Integer(_) => Found::Integer,
            NodeKind::Float(_) => Found::Float,
            NodeKind::Boolean(_) => Found::Boolean,
            NodeKind::Nil => Found::Nil,
            NodeKind::Symbol(_) => Found::Symbol,
            NodeKind::Keyword(_) => Found::Keyword,
            NodeKind::List(_) => Found::List,
            NodeKind::Vector(_) => Found::Vector,
            NodeKind::Map(_) => Found::Map,
        }
    }
}

/// Where something unexpected was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    TopLevel,
    Object,
    Relation,
    Value,
    Styles,
    Setters,
    Menu,
    MenuItem,
    Tag,
    Options,
}

/// The kind of value a keyword needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    Symbol,
    String,
    Boolean,
    Integer,
    Scalar,
    MenuValue,
}

impl Expected {
    pub fn accepts(self, node: &Node) -> bool {
        use NodeKind as N;
        let scalar = matches!(
            node.kind,
            N::String(_) | N::Integer(_) | N::Float(_) | N::Boolean(_) | N::Symbol(_)
        );
        match self {
            Expected::Symbol => matches!(node.kind, N::Symbol(_)),
            Expected::String => matches!(node.kind, N::String(_)),
            Expected::Boolean => matches!(node.kind, N::Boolean(_)),
            Expected::Integer => matches!(node.kind, N::Integer(_)),
            Expected::Scalar => scalar,
            Expected::MenuValue => scalar || node.head_symbol() == Some(Form::Translate.name()),
        }
    }
}

/// What a duplicate attribute belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeOwner {
    Tag,
    MenuItem,
    Section,
    Submenu,
}

impl AttributeOwner {
    pub fn name(self) -> &'static str {
        match self {
            AttributeOwner::Tag => "tag",
            AttributeOwner::MenuItem => "menu item",
            AttributeOwner::Section => "section",
            AttributeOwner::Submenu => "submenu",
        }
    }
}
