//! What a file means, once the shorthand is expanded and the structure has
//! been checked. This is what the analyzer produces and the emitter reads.
//!
//! The types only allow what the language allows: for example, the attributes
//! of a tag are always scalars.

use crate::ast::{Node, NodeKind, Span};
use crate::syntax::{BasicType, Form};

mod print;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub usings: Vec<Using>,
    /// Where the translations of this file are. GTK does not pass it on to the
    /// templates of list items, so the emitter has to write it in each.
    pub translation_domain: Option<TranslationDomain>,
    /// The objects at the top level of the file.
    pub objects: Vec<Object>,
    pub menus: Vec<Menu>,
    pub template: Option<Template>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Using {
    pub library: String,
    /// The version as it was written, so that 4.0 does not become 4.
    pub version: String,
    /// Whether anything in the file is from this library.
    pub is_used: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TranslationDomain {
    pub name: String,
    pub span: Span,
}

/// The name of a type: `Namespace.Class` if a library defines it, or
/// `app/Name` if the application does.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeName {
    /// The library that defines the type, like `Gtk`, or `None` if the
    /// application does.
    pub library: Option<String>,
    /// The name on its own, like `Box`, without the library or `app/`.
    pub name: String,
    pub span: Span,
}

impl TypeName {
    /// Whether this is the type `library.name`.
    pub fn is(&self, library: &str, name: &str) -> bool {
        self.library.as_deref() == Some(library) && self.name == name
    }
}

/// An id that is being defined.
#[derive(Debug, Clone, PartialEq)]
pub struct Id {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub type_name: TypeName,
    pub body: Body,
    pub span: Span,
}

/// A template nested inside an object is a separate document, which GTK
/// embeds as text, so its ids are separate from those around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub name: TypeName,
    pub extends: Option<TypeName>,
    pub body: Body,
    pub span: Span,
}

/// What objects and templates have in common.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Body {
    pub id: Option<Id>,
    pub properties: Vec<Property>,
    pub children: Vec<Object>,
    pub relations: Vec<Relation>,
    pub signals: Vec<Signal>,
    pub tags: Vec<Tag>,
    pub templates: Vec<Template>,
}

impl Body {
    /// The objects directly inside, however they are attached.
    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        let related = self.relations.iter().flat_map(|r| &r.children);
        let values = self.properties.iter().filter_map(|p| match &p.value {
            Value::Object(object) => Some(&**object),
            _ => None,
        });
        self.children.iter().chain(related).chain(values)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub name: String,
    pub value: Value,
    /// The shorthand form this property came from, if it was not written out.
    pub from: Option<Form>,
    pub name_span: Span,
    pub span: Span,
}

/// Children that are attached in a particular way, like `(:top ...)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Relation {
    pub name: String,
    pub children: Vec<Object>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub name: String,
    pub name_span: Span,
    pub callback: String,
    pub after: Option<bool>,
    pub swapped: Option<bool>,
    pub object: Option<String>,
    pub span: Span,
}

/// One custom XML element of a GtkBuilder definition.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub name: String,
    pub attributes: Vec<Attribute<Scalar>>,
    pub content: Vec<TagContent>,
    pub span: Span,
}

impl Tag {
    /// A tag without attributes.
    pub fn new(name: &str, content: Vec<TagContent>, span: Span) -> Tag {
        Tag {
            name: name.to_string(),
            attributes: vec![],
            content,
            span,
        }
    }

    pub fn with(mut self, attribute: Attribute<Scalar>) -> Tag {
        self.attributes.push(attribute);
        self
    }

    /// The attribute called `attribute`, if it holds a name.
    pub fn name_in(&self, attribute: &str) -> Option<(&Attribute<Scalar>, &str)> {
        let attribute = self.attributes.iter().find(|a| a.name == attribute)?;
        match &attribute.value.kind {
            ScalarKind::Symbol(text) | ScalarKind::String(text) => Some((attribute, text)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TagContent {
    Text(Text),
    Tag(Tag),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute<V> {
    pub name: String,
    pub value: V,
    pub name_span: Span,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    /// Always there at the top level, and optional in a menu that is written
    /// as the value of a property.
    pub id: Option<Id>,
    pub children: Vec<MenuChild>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuChild {
    Item(MenuItem),
    Section(MenuGroup),
    Submenu(MenuGroup),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub attributes: Vec<Attribute<Text>>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MenuGroup {
    pub attributes: Vec<Attribute<Text>>,
    pub children: Vec<MenuChild>,
    pub span: Span,
}

/// The value of a property.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(Text),
    /// Plain values, because GTK reads a vector as the lines of one text.
    Vector {
        items: Vec<Scalar>,
        span: Span,
    },
    Binding(Binding),
    /// A binding to an expression, like `(bind (lookup ...))`.
    ExpressionBinding(Expression),
    /// The expression itself, for a property that holds one.
    Expression(Expression),
    Object(Box<Object>),
    Menu(Menu),
}

/// A value that becomes plain text in the XML.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    Scalar(Scalar),
    Translatable(Translatable),
    /// The target of an action: a string, a number or a boolean, of which GTK
    /// also needs the type. An integer fits in 32 bits.
    Target(Scalar),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scalar {
    pub kind: ScalarKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScalarKind {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Symbol(String),
}

impl Scalar {
    pub fn from_node(node: &Node) -> Option<Scalar> {
        let kind = match &node.kind {
            NodeKind::String(text) => ScalarKind::String(text.clone()),
            NodeKind::Integer(value) => ScalarKind::Integer(*value),
            NodeKind::Float(value) => ScalarKind::Float(*value),
            NodeKind::Boolean(value) => ScalarKind::Boolean(*value),
            NodeKind::Symbol(name) => ScalarKind::Symbol(name.clone()),
            NodeKind::Nil
            | NodeKind::Keyword(_)
            | NodeKind::List(_)
            | NodeKind::Vector(_)
            | NodeKind::Map(_) => return None,
        };
        Some(Scalar {
            kind,
            span: node.span,
        })
    }

    pub fn symbol(name: &str, span: Span) -> Scalar {
        Scalar {
            kind: ScalarKind::Symbol(name.to_string()),
            span,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Translatable {
    pub text: String,
    pub context: Option<String>,
    pub comments: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    /// The id of an object, or `template`.
    pub source: String,
    pub property: String,
    pub property_span: Span,
    /// Whether the value is also copied when the interface is loaded.
    pub sync_create: bool,
    pub inverted: bool,
    pub bidirectional: bool,
    pub span: Span,
}

/// Something GTK evaluates to get a value.
#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    /// The id of an object, or `template`.
    Object(String),
    /// The object the expression is evaluated for.
    This,
    Lookup(Lookup),
    /// A fixed value.
    Constant(Text),
    /// The value of the first of these that has one.
    Try(Vec<Expression>),
    Closure(Closure),
}

/// Calls a function of the application.
#[derive(Debug, Clone, PartialEq)]
pub struct Closure {
    pub function: String,
    pub arguments: Vec<Expression>,
    pub returns: ReturnType,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReturnType {
    Basic(BasicType),
    Class(TypeName),
}

/// Reads one property of what `source` evaluates to. A `lookup` form with
/// several properties becomes one of these inside another.
#[derive(Debug, Clone, PartialEq)]
pub struct Lookup {
    pub property: String,
    pub property_span: Span,
    pub source: Box<Expression>,
    /// The type of the source, for when GTK cannot know it.
    pub source_type: Option<TypeName>,
    pub span: Span,
}
