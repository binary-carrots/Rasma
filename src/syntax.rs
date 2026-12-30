//! The brackets, special forms and basic types of the language.

/// How a binding refers to the template being defined. No object can have
/// this id.
pub const TEMPLATE_ID: &str = "template";

/// How an expression refers to the object it is evaluated for. No object can
/// have this id either.
pub const THIS_ID: &str = "this";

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

    pub fn from_closer(character: char) -> Option<Collection> {
        match character {
            ')' => Some(Collection::List),
            ']' => Some(Collection::Vector),
            '}' => Some(Collection::Map),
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
    TranslationDomain,
    Template,
    On,
    Tag,
    Translate,
    Bind,
    Lookup,
    Try,
    Closure,
    Menu,
    Margins,
    Layout,
    Accessibility,
    Set,
    Unset,
    Response,
    Condition,
    And,
    Or,
    Widgets,
    Strings,
    Offsets,
    Mark,
    Styles,
}

impl Form {
    pub fn from_name(name: &str) -> Option<Form> {
        match name {
            "using" => Some(Form::Using),
            "translation-domain" => Some(Form::TranslationDomain),
            "template" => Some(Form::Template),
            "on" => Some(Form::On),
            "tag" => Some(Form::Tag),
            "_" => Some(Form::Translate),
            "bind" => Some(Form::Bind),
            "lookup" => Some(Form::Lookup),
            "try" => Some(Form::Try),
            "closure" => Some(Form::Closure),
            "menu" => Some(Form::Menu),
            "margins" => Some(Form::Margins),
            "layout" => Some(Form::Layout),
            "accessibility" => Some(Form::Accessibility),
            "set" => Some(Form::Set),
            "unset" => Some(Form::Unset),
            "response" => Some(Form::Response),
            "condition" => Some(Form::Condition),
            "and" => Some(Form::And),
            "or" => Some(Form::Or),
            "widgets" => Some(Form::Widgets),
            "strings" => Some(Form::Strings),
            "offsets" => Some(Form::Offsets),
            "mark" => Some(Form::Mark),
            "styles" => Some(Form::Styles),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Form::Using => "using",
            Form::TranslationDomain => "translation-domain",
            Form::Template => "template",
            Form::On => "on",
            Form::Tag => "tag",
            Form::Translate => "_",
            Form::Bind => "bind",
            Form::Lookup => "lookup",
            Form::Try => "try",
            Form::Closure => "closure",
            Form::Menu => "menu",
            Form::Margins => "margins",
            Form::Layout => "layout",
            Form::Accessibility => "accessibility",
            Form::Set => "set",
            Form::Unset => "unset",
            Form::Response => "response",
            Form::Condition => "condition",
            Form::And => "and",
            Form::Or => "or",
            Form::Widgets => "widgets",
            Form::Strings => "strings",
            Form::Offsets => "offsets",
            Form::Mark => "mark",
            Form::Styles => "styles",
        }
    }

    /// Whether the form is written directly inside an object, next to its
    /// properties. Such a form is never a value.
    pub fn is_part_of_object(self) -> bool {
        match self {
            Form::On
            | Form::Tag
            | Form::Margins
            | Form::Layout
            | Form::Accessibility
            | Form::Set
            | Form::Unset
            | Form::Response
            | Form::Condition
            | Form::Widgets
            | Form::Strings
            | Form::Offsets
            | Form::Mark
            | Form::Styles => true,
            Form::Using
            | Form::TranslationDomain
            | Form::Template
            | Form::Translate
            | Form::Bind
            | Form::Lookup
            | Form::Try
            | Form::Closure
            | Form::Menu
            | Form::And
            | Form::Or => false,
        }
    }

    /// An example of the form written correctly.
    pub fn usage(self) -> &'static str {
        match self {
            Form::Using => "(using Gtk 4.0)",
            Form::TranslationDomain => "(translation-domain \"org.example.App\")",
            Form::Template => "(template MyWindow :extends Adw.ApplicationWindow ...)",
            Form::On => "(on clicked save_file)",
            Form::Tag => "(tag name :attribute value content)",
            Form::Translate => "(_ \"Hello\" :context \"menu\")",
            Form::Bind => "(bind template :property)",
            Form::Lookup => "(lookup template :item :as app/Song :title)",
            Form::Try => "(try (lookup song :title) \"Untitled\")",
            Form::Closure => "(closure format_size (lookup file :size) :returns string)",
            Form::Menu => "(menu :id primary-menu (item :label \"Open\" :action \"app.open\"))",
            Form::Margins => "(margins :all 12)",
            Form::Layout => "(layout :column 1 :row 0)",
            Form::Accessibility => "(accessibility :label \"Close\" :described-by hint)",
            Form::Set => "(set box :orientation vertical :spacing 6)",
            Form::Unset => "(unset button :child)",
            Form::Response => "(response delete \"Delete\" :appearance destructive)",
            Form::Condition => "(condition :max-width 500sp)",
            Form::And => "(and :min-width 400sp :max-width 800sp)",
            Form::Or => "(or :max-width 400sp :max-height 300sp)",
            Form::Widgets => "(widgets button1 button2)",
            Form::Strings => "(strings \"Violin\" \"Guitar\" (_ \"Harp\"))",
            Form::Offsets => "(offsets :low 0.3 :almost-full 0.9)",
            Form::Mark => "(mark 0 (_ \"Origin\") :position top)",
            Form::Styles => "(styles \"suggested-action\" \"pill\")",
        }
    }
}

/// The types that are not classes. They are written in lowercase, to tell them
/// apart from classes, and GTK has other names for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasicType {
    String,
    Int,
    Bool,
    Double,
}

impl BasicType {
    pub fn from_name(name: &str) -> Option<BasicType> {
        match name {
            "string" => Some(BasicType::String),
            "int" => Some(BasicType::Int),
            "bool" => Some(BasicType::Bool),
            "double" => Some(BasicType::Double),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BasicType::String => "string",
            BasicType::Int => "int",
            BasicType::Bool => "bool",
            BasicType::Double => "double",
        }
    }
}
