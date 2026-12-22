//! Errors are data. An [`Error`] says what went wrong and where, and nothing
//! here knows how it should be worded: that is the job of [`crate::render`].
//!
//! The reader stops at its first error. The analyzer collects all of them.

use crate::ast::{Node, NodeKind, Span};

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
    UnclosedCollection(Collection),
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
            ErrorKind::UnclosedCollection(_) => "unclosed-collection",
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    List,
    Vector,
    Map,
}

impl Collection {
    pub fn from_opener(character: char) -> Option<Collection> {
        match character {
            '(' => Some(Collection::List),
            '[' => Some(Collection::Vector),
            '{' => Some(Collection::Map),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Collection::List => "list",
            Collection::Vector => "vector",
            Collection::Map => "map",
        }
    }

    pub fn opener(self) -> char {
        match self {
            Collection::List => '(',
            Collection::Vector => '[',
            Collection::Map => '{',
        }
    }

    pub fn closer(self) -> char {
        match self {
            Collection::List => ')',
            Collection::Vector => ']',
            Collection::Map => '}',
        }
    }
}

/// Syntax that Clojure has and Rasma does not: sets, tagged literals,
/// discards, character literals and metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsupported {
    Hash,
    Backslash,
    Caret,
}

impl Unsupported {
    pub fn from_start(character: char) -> Option<Unsupported> {
        match character {
            '#' => Some(Unsupported::Hash),
            '\\' => Some(Unsupported::Backslash),
            '^' => Some(Unsupported::Caret),
            _ => None,
        }
    }

    pub fn character(self) -> char {
        match self {
            Unsupported::Hash => '#',
            Unsupported::Backslash => '\\',
            Unsupported::Caret => '^',
        }
    }
}

/// The forms with a meaning of their own. A list that starts with any other
/// name is an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Using,
    Template,
    On,
    Tag,
    Translate,
    Bind,
    Menu,
    Margins,
    Setters,
    Styles,
}

impl Form {
    pub fn from_name(name: &str) -> Option<Form> {
        match name {
            "using" => Some(Form::Using),
            "template" => Some(Form::Template),
            "on" => Some(Form::On),
            "tag" => Some(Form::Tag),
            "_" => Some(Form::Translate),
            "bind" => Some(Form::Bind),
            "menu" => Some(Form::Menu),
            "margins" => Some(Form::Margins),
            "setters" => Some(Form::Setters),
            "styles" => Some(Form::Styles),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Form::Using => "using",
            Form::Template => "template",
            Form::On => "on",
            Form::Tag => "tag",
            Form::Translate => "_",
            Form::Bind => "bind",
            Form::Menu => "menu",
            Form::Margins => "margins",
            Form::Setters => "setters",
            Form::Styles => "styles",
        }
    }

    /// An example of the form written correctly.
    pub fn usage(self) -> &'static str {
        match self {
            Form::Using => "(using Gtk 4.0)",
            Form::Template => "(template MyWindow :extends Adw.ApplicationWindow ...)",
            Form::On => "(on clicked save_file)",
            Form::Tag => "(tag name :attribute value content)",
            Form::Translate => "(_ \"Hello\" :context \"menu\")",
            Form::Bind => "(bind template.property)",
            Form::Menu => "(menu primary-menu (section {:label \"Open\" :action \"app.open\"}))",
            Form::Margins => "(margins :all 12)",
            Form::Setters => "(setters {box.orientation vertical})",
            Form::Styles => "(styles [\"suggested-action\" \"pill\"])",
        }
    }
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
