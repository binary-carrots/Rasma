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
    /// `name(...)`, which other languages use to call a function.
    NameBeforeBracket {
        name: String,
    },
    /// More brackets inside each other than `limit`.
    TooDeep {
        limit: usize,
    },

    // Analyzer errors
    MalformedForm(Form),
    EmptyMenuItem,
    /// A menu at the top level has no id.
    MissingMenuId,
    MisplacedForm(Form),
    /// A list that starts with a name very close to that of a form.
    UnknownForm {
        name: String,
        suggestion: &'static str,
    },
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
        /// The kind of value it needs, if that is known.
        expected: Option<Expected>,
    },
    /// Another keyword is where the value should be, and has no value either.
    KeywordAsValue {
        keyword: String,
        found: String,
    },
    /// `spacing 6` in an object, instead of `:spacing 6`.
    PropertyWithoutColon {
        name: String,
    },
    WrongValueType {
        keyword: String,
        expected: Expected,
        found: Found,
    },
    /// A form that belongs in an object, like `margins`, where the value of the
    /// property `keyword` should be. That value is probably missing.
    FormAsValue {
        form: Form,
        keyword: String,
        key: Span,
    },
    /// An integer that does not fit in 32 bits, as an action target or a fixed
    /// value in an expression.
    NotInt32 {
        is_target: bool,
    },
    /// Options on a `bind` that holds an expression, which GTK has none for.
    OptionsOnExpression,
    /// A second step in a `bind` that reads one property.
    ChainInBinding,
    /// `object.property`, which Rasma writes as `object :property`.
    DottedProperty {
        object: String,
        property: String,
    },
    /// A lookup reads from `this` without `:as`, which aborts GTK.
    UntypedThis,
    /// A closure without `:returns`.
    MissingReturnType,
    InvalidReturnType {
        name: String,
    },
    /// `:as` at the end of a lookup, where no property uses it.
    TypeWithoutProperty,
    /// `:as` right after another one in a lookup, for the same property.
    ConsecutiveTypes {
        first: Span,
    },
    UnknownOption {
        form: Form,
        option: String,
        allowed: Vec<&'static str>,
        suggestion: Option<&'static str>,
    },
    /// A name in an `accessibility` form that GTK does not have.
    UnknownAccessibilityName {
        name: String,
        suggestion: Option<String>,
    },
    /// Several ids for one relation, of which GTK would only keep the last.
    ListInRelation {
        name: String,
    },
    /// The value of a test in a `condition`, which is a length or a ratio.
    InvalidTestValue {
        name: String,
        is_ratio: bool,
    },
    /// Tests side by side in a `condition`, without `and` or `or`.
    UngroupedTests,
    /// `:condition` on a breakpoint, which GTK cannot read from a file.
    ConditionAsProperty,
    /// A second condition in one breakpoint.
    MultipleConditions {
        first: Span,
    },
    /// The appearance of a dialog's button, which aborts GTK if it is wrong.
    UnknownAppearance {
        name: String,
        suggestion: Option<&'static str>,
    },
    /// A mark cannot be on that side of a scale.
    UnknownPosition {
        name: String,
        suggestion: Option<&'static str>,
    },
    /// Two buttons of one dialog with the same id.
    DuplicateResponse {
        id: String,
        first: Span,
    },
    /// The same widget is listed twice in a `widgets` form.
    DuplicateWidget {
        id: String,
        first: Span,
    },
    /// A size group with a widget and something inside it.
    NestedWidgets {
        inner: String,
        outer: String,
    },
    /// `nil` as a value, which nothing in Rasma has.
    NilValue,
    /// `(_ "text")` in a vector, which GTK cannot translate item by item.
    TranslationInVector,
    MapNotSupported,
    DuplicateUsing {
        library: String,
        first: Span,
    },
    /// `(using app 1)`, but `app` stands for the application.
    ReservedLibrary,
    DuplicateId {
        id: String,
        first: Span,
    },
    /// `template` or `this` was used as an id.
    ReservedId {
        name: String,
    },
    /// `from` and `first_from` are the shorthand forms the properties came
    /// from, if they were not written out.
    DuplicateProperty {
        name: String,
        first: Span,
        from: Option<Form>,
        first_from: Option<Form>,
    },
    DuplicateExtends {
        first: String,
    },
    /// `name` is written as it is in the source, with the colon.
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
    MultipleTranslationDomains {
        first: Span,
    },
    MultipleTemplates {
        first: Span,
    },
    /// A second template in one list item factory.
    MultipleItemTemplates {
        first: Span,
    },
    /// A template in a list item factory for a type that is not an item.
    /// `name` is written as it is in the source.
    InvalidItemTemplate {
        name: String,
    },
    /// A child in the template of a list item, which aborts GTK. `has_child`
    /// is whether the type has a `child` property to use instead.
    ChildOfItemTemplate {
        has_child: bool,
    },
    InvalidTypeName {
        name: String,
        /// Types that may be meant. Only the checker knows any.
        suggestions: Vec<String>,
        /// What it looks like, if not a type.
        guess: Option<Guess>,
    },
    InvalidTemplateName {
        name: String,
    },
    MissingUsing {
        library: String,
    },
    /// A library that is declared with other capital letters.
    MisspeltLibrary {
        library: String,
        declared: String,
    },
    UnsupportedGtkVersion {
        version: String,
    },
    UnknownId {
        name: String,
        suggestion: Option<String>,
    },

    // Checker errors. The names of types are written as in the source.
    /// A library does not have this type.
    UnknownType {
        library: String,
        name: String,
        suggestion: Option<String>,
    },
    UnknownProperty {
        type_name: String,
        property: String,
        usage: Usage,
        suggestion: Option<String>,
        /// The signal of that name, if there is one.
        signal: Option<String>,
    },
    /// A property that can be read, and not set.
    ReadOnlyProperty {
        property: String,
    },
    UnknownSignal {
        type_name: String,
        signal: String,
        suggestion: Option<String>,
    },
    /// `signal::detail`, for a signal that has no details.
    SignalDetail {
        signal: String,
    },
    /// A form that only a widget can have, on something else.
    NotAWidget {
        form: Form,
        type_name: String,
    },
    /// A name that is not a value of an enum or a set of flags.
    UnknownChoice {
        type_name: String,
        name: String,
        is_flags: bool,
        known: Vec<String>,
        suggestion: Option<String>,
    },
    WrongPropertyValue {
        property: String,
        /// Where its name is. An object can be there because the value is
        /// missing, and the next child was taken for it.
        key: Span,
        expected: PropertyType,
        found: FoundValue,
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
            ErrorKind::NameBeforeBracket { .. } => "name-before-bracket",
            ErrorKind::TooDeep { .. } => "too-deep",
            ErrorKind::MalformedForm(_) => "malformed-form",
            ErrorKind::EmptyMenuItem => "empty-menu-item",
            ErrorKind::MissingMenuId => "missing-menu-id",
            ErrorKind::MisplacedForm(_) => "misplaced-form",
            ErrorKind::UnknownForm { .. } => "unknown-form",
            ErrorKind::UnexpectedForm { .. } => "unexpected-form",
            ErrorKind::EmptyList => "empty-list",
            ErrorKind::InvalidListHead { .. } => "invalid-list-head",
            ErrorKind::MissingValue { .. } => "missing-value",
            ErrorKind::KeywordAsValue { .. } => "keyword-as-value",
            ErrorKind::PropertyWithoutColon { .. } => "property-without-colon",
            ErrorKind::WrongValueType { .. } => "wrong-value-type",
            ErrorKind::FormAsValue { .. } => "form-as-value",
            ErrorKind::NotInt32 { .. } => "not-int32",
            ErrorKind::OptionsOnExpression => "options-on-expression",
            ErrorKind::ChainInBinding => "chain-in-binding",
            ErrorKind::DottedProperty { .. } => "dotted-property",
            ErrorKind::MissingReturnType => "missing-return-type",
            ErrorKind::InvalidReturnType { .. } => "invalid-return-type",
            ErrorKind::TypeWithoutProperty => "type-without-property",
            ErrorKind::ConsecutiveTypes { .. } => "consecutive-types",
            ErrorKind::UntypedThis => "untyped-this",
            ErrorKind::UnknownOption { .. } => "unknown-option",
            ErrorKind::UnknownAccessibilityName { .. } => "unknown-accessibility-name",
            ErrorKind::ListInRelation { .. } => "list-in-relation",
            ErrorKind::InvalidTestValue { .. } => "invalid-test-value",
            ErrorKind::UngroupedTests => "ungrouped-tests",
            ErrorKind::ConditionAsProperty => "condition-as-property",
            ErrorKind::MultipleConditions { .. } => "multiple-conditions",
            ErrorKind::UnknownAppearance { .. } => "unknown-appearance",
            ErrorKind::UnknownPosition { .. } => "unknown-position",
            ErrorKind::DuplicateResponse { .. } => "duplicate-response",
            ErrorKind::DuplicateWidget { .. } => "duplicate-widget",
            ErrorKind::NestedWidgets { .. } => "nested-widgets",
            ErrorKind::NilValue => "nil-value",
            ErrorKind::TranslationInVector => "translation-in-vector",
            ErrorKind::MapNotSupported => "map-not-supported",
            ErrorKind::DuplicateUsing { .. } => "duplicate-using",
            ErrorKind::ReservedLibrary => "reserved-library",
            ErrorKind::DuplicateId { .. } => "duplicate-id",
            ErrorKind::ReservedId { .. } => "reserved-id",
            ErrorKind::DuplicateProperty { .. } => "duplicate-property",
            ErrorKind::DuplicateExtends { .. } => "duplicate-extends",
            ErrorKind::DuplicateOption { .. } => "duplicate-option",
            ErrorKind::DuplicateAttribute { .. } => "duplicate-attribute",
            ErrorKind::InvalidTagName { .. } => "invalid-tag-name",
            ErrorKind::MultipleTranslationDomains { .. } => "multiple-translation-domains",
            ErrorKind::MultipleTemplates { .. } => "multiple-templates",
            ErrorKind::MultipleItemTemplates { .. } => "multiple-item-templates",
            ErrorKind::InvalidItemTemplate { .. } => "invalid-item-template",
            ErrorKind::ChildOfItemTemplate { .. } => "child-of-item-template",
            ErrorKind::InvalidTypeName { .. } => "invalid-type-name",
            ErrorKind::InvalidTemplateName { .. } => "invalid-template-name",
            ErrorKind::MissingUsing { .. } => "missing-using",
            ErrorKind::MisspeltLibrary { .. } => "misspelt-library",
            ErrorKind::UnsupportedGtkVersion { .. } => "unsupported-gtk-version",
            ErrorKind::UnknownId { .. } => "unknown-id",
            ErrorKind::UnknownType { .. } => "unknown-type",
            ErrorKind::UnknownProperty { .. } => "unknown-property",
            ErrorKind::ReadOnlyProperty { .. } => "read-only-property",
            ErrorKind::UnknownSignal { .. } => "unknown-signal",
            ErrorKind::SignalDetail { .. } => "signal-detail",
            ErrorKind::NotAWidget { .. } => "not-a-widget",
            ErrorKind::UnknownChoice { .. } => "unknown-choice",
            ErrorKind::WrongPropertyValue { .. } => "wrong-property-value",
        }
    }
}

/// What a property of a library type holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyType {
    Boolean,
    Integer,
    /// The GIR files describe both of these in the same way.
    IntegerOrCharacter,
    Number,
    Text,
    /// An object of this class, or with this interface.
    Object(String),
    /// One of the values of an enum, like `Gtk.Align`, or several flags.
    Choice {
        type_name: String,
        known: Vec<String>,
    },
    /// Something else, like a `Pango.AttrList`.
    Other(String),
}

/// The value that a property was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoundValue {
    String(String),
    Integer,
    Float,
    Boolean,
    Symbol(String),
    Translatable,
    Vector,
    /// An object, with its type.
    Object(String),
    /// The id of an object of another type.
    Reference {
        id: String,
        type_name: String,
    },
    Menu,
}

/// What a list in an object looks like, when its name is not that of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guess {
    /// `(clicked save_file)`
    Signal,
    /// `(top (Gtk.Label))`
    Relation,
}

/// How a property is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usage {
    /// Its name is written out where it is set, or in a `bind`.
    Plain,
    /// A shorthand form sets it.
    Shorthand(Form),
    /// A `lookup` reads it, where `:as` can name a more specific type.
    Lookup,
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
    Vector,
    Lookup,
    Try,
    Closure,
    Widgets,
    Strings,
    Styles,
    Unset,
    Condition,
    Menu,
    MenuItem,
    Tag,
    /// Among the options of this form.
    Options(Form),
}

/// The kind of value a keyword needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    Symbol,
    /// The name of a type.
    Type,
    String,
    Boolean,
    Integer,
    /// A number that is not negative.
    Amount,
    Scalar,
    /// Anything that becomes plain text: a scalar or a `(_ "text")` form.
    Text,
    /// The target of an action: a string, a number or a boolean.
    Target,
}

/// What a duplicate attribute belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeOwner {
    Tag,
    MenuItem,
    Section,
    Submenu,
    /// Any other form with attributes, like `layout`.
    Form(Form),
}
