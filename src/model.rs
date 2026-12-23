//! What a file means, once the shorthand is expanded and the structure has
//! been checked. This is what the analyzer produces and the emitter will read.
//!
//! The types only allow what the language allows: for example, the attributes
//! of a tag are always scalars.

use crate::ast::{Node, NodeKind, Span};
use crate::edn::Edn;
use crate::syntax::Form;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub usings: Vec<Using>,
    /// The objects at the top level of the file.
    pub objects: Vec<Object>,
    pub menus: Vec<Menu>,
    pub template: Option<Template>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Using {
    pub library: String,
    /// The version as it was written, so that 4.10 does not become 4.1.
    pub version: String,
    pub span: Span,
}

/// Who defines a type: a library, written `Namespace.Class`, or the
/// application, written `app/Name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Library,
    App,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeName {
    /// The name, without the `app/` prefix.
    pub name: String,
    pub origin: Origin,
    pub span: Span,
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
    pub id: Id,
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
    Nil(Span),
    Vector { items: Vec<Value>, span: Span },
    Binding(Binding),
    Object(Box<Object>),
}

/// A value that becomes plain text in the XML.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    Scalar(Scalar),
    Translatable(Translatable),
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
    pub span: Span,
}

// --- Printing the model ----------------------------------------------------

impl Model {
    /// The model as EDN text without spans, to make it easy to read.
    pub fn to_edn_text(&self) -> String {
        Edn::Map(vec![
            ("usings", list(&self.usings, Using::to_edn)),
            ("objects", list(&self.objects, Object::to_edn)),
            ("menus", list(&self.menus, Menu::to_edn)),
            (
                "template",
                self.template.as_ref().map_or(Edn::Nil, Template::to_edn),
            ),
        ])
        .to_string()
    }
}

fn list<T>(items: &[T], to_edn: impl Fn(&T) -> Edn) -> Edn {
    Edn::Vector(items.iter().map(to_edn).collect())
}

fn string(text: &str) -> Edn {
    Edn::String(text.to_string())
}

fn optional_string(text: Option<&str>) -> Edn {
    text.map_or(Edn::Nil, string)
}

impl Using {
    fn to_edn(&self) -> Edn {
        Edn::Map(vec![
            ("library", string(&self.library)),
            ("version", string(&self.version)),
        ])
    }
}

impl Origin {
    fn to_edn(self) -> Edn {
        Edn::Keyword(match self {
            Origin::Library => "library",
            Origin::App => "app",
        })
    }
}

impl Object {
    pub(crate) fn to_edn(&self) -> Edn {
        let mut entries = vec![
            ("kind", Edn::Keyword("object")),
            ("type", string(&self.type_name.name)),
            ("origin", self.type_name.origin.to_edn()),
        ];
        entries.extend(self.body.to_entries());
        Edn::Map(entries)
    }
}

impl Template {
    fn to_edn(&self) -> Edn {
        let extends = self.extends.as_ref().map_or(Edn::Nil, |parent| {
            Edn::Map(vec![
                ("type", string(&parent.name)),
                ("origin", parent.origin.to_edn()),
            ])
        });
        let mut entries = vec![
            ("kind", Edn::Keyword("template")),
            ("name", string(&self.name.name)),
            ("origin", self.name.origin.to_edn()),
            ("extends", extends),
        ];
        entries.extend(self.body.to_entries());
        Edn::Map(entries)
    }
}

impl Body {
    fn to_entries(&self) -> Vec<(&'static str, Edn)> {
        vec![
            (
                "id",
                optional_string(self.id.as_ref().map(|id| id.name.as_str())),
            ),
            ("properties", list(&self.properties, Property::to_edn)),
            ("children", list(&self.children, Object::to_edn)),
            ("relations", list(&self.relations, Relation::to_edn)),
            ("signals", list(&self.signals, Signal::to_edn)),
            ("tags", list(&self.tags, Tag::to_edn)),
            ("templates", list(&self.templates, Template::to_edn)),
        ]
    }
}

impl Property {
    fn to_edn(&self) -> Edn {
        let mut entries = vec![("name", string(&self.name)), ("value", self.value.to_edn())];
        if let Some(form) = self.from {
            entries.push(("from", string(form.name())));
        }
        Edn::Map(entries)
    }
}

impl Relation {
    fn to_edn(&self) -> Edn {
        Edn::Map(vec![
            ("name", string(&self.name)),
            ("children", list(&self.children, Object::to_edn)),
        ])
    }
}

impl Signal {
    pub(crate) fn to_edn(&self) -> Edn {
        let mut options = Vec::new();
        if let Some(after) = self.after {
            options.push(("after", Edn::Boolean(after)));
        }
        if let Some(swapped) = self.swapped {
            options.push(("swapped", Edn::Boolean(swapped)));
        }
        if let Some(object) = &self.object {
            options.push(("object", string(object)));
        }
        Edn::Map(vec![
            ("kind", Edn::Keyword("signal")),
            ("name", string(&self.name)),
            ("callback", string(&self.callback)),
            ("options", Edn::Map(options)),
        ])
    }
}

impl Tag {
    pub(crate) fn to_edn(&self) -> Edn {
        Edn::Map(vec![
            ("kind", Edn::Keyword("tag")),
            ("name", string(&self.name)),
            (
                "attributes",
                list(&self.attributes, |attribute| {
                    attribute.to_edn(Scalar::to_edn)
                }),
            ),
            (
                "content",
                list(&self.content, |content| match content {
                    TagContent::Text(text) => text.to_edn(),
                    TagContent::Tag(tag) => tag.to_edn(),
                }),
            ),
        ])
    }
}

impl<V> Attribute<V> {
    fn to_edn(&self, value_to_edn: impl Fn(&V) -> Edn) -> Edn {
        Edn::Map(vec![
            ("name", string(&self.name)),
            ("value", value_to_edn(&self.value)),
        ])
    }
}

fn menu_attributes(attributes: &[Attribute<Text>]) -> Edn {
    list(attributes, |attribute| attribute.to_edn(Text::to_edn))
}

impl Menu {
    pub(crate) fn to_edn(&self) -> Edn {
        Edn::Map(vec![
            ("kind", Edn::Keyword("menu")),
            ("id", string(&self.id.name)),
            ("children", list(&self.children, MenuChild::to_edn)),
        ])
    }
}

impl MenuChild {
    fn to_edn(&self) -> Edn {
        let group_to_edn = |kind, group: &MenuGroup| {
            Edn::Map(vec![
                ("kind", Edn::Keyword(kind)),
                ("attributes", menu_attributes(&group.attributes)),
                ("children", list(&group.children, MenuChild::to_edn)),
            ])
        };
        match self {
            MenuChild::Item(item) => Edn::Map(vec![
                ("kind", Edn::Keyword("item")),
                ("attributes", menu_attributes(&item.attributes)),
            ]),
            MenuChild::Section(group) => group_to_edn("section", group),
            MenuChild::Submenu(group) => group_to_edn("submenu", group),
        }
    }
}

impl Value {
    pub(crate) fn to_edn(&self) -> Edn {
        match self {
            Value::Text(text) => text.to_edn(),
            Value::Nil(_) => Edn::Map(vec![("kind", Edn::Keyword("nil")), ("value", Edn::Nil)]),
            Value::Vector { items, .. } => Edn::Map(vec![
                ("kind", Edn::Keyword("vector")),
                ("items", list(items, Value::to_edn)),
            ]),
            Value::Binding(binding) => Edn::Map(vec![
                ("kind", Edn::Keyword("binding")),
                ("source", string(&binding.source)),
                ("property", string(&binding.property)),
            ]),
            Value::Object(object) => object.to_edn(),
        }
    }
}

impl Text {
    fn to_edn(&self) -> Edn {
        match self {
            Text::Scalar(scalar) => scalar.to_edn(),
            Text::Translatable(translatable) => Edn::Map(vec![
                ("kind", Edn::Keyword("translatable")),
                ("text", string(&translatable.text)),
                ("context", optional_string(translatable.context.as_deref())),
                (
                    "comments",
                    optional_string(translatable.comments.as_deref()),
                ),
            ]),
        }
    }
}

impl Scalar {
    fn to_edn(&self) -> Edn {
        let (kind, value) = match &self.kind {
            ScalarKind::String(text) => ("string", string(text)),
            ScalarKind::Integer(value) => ("integer", Edn::Integer(*value)),
            ScalarKind::Float(value) => ("float", Edn::Float(*value)),
            ScalarKind::Boolean(value) => ("boolean", Edn::Boolean(*value)),
            ScalarKind::Symbol(name) => ("symbol", Edn::Symbol(name.clone())),
        };
        Edn::Map(vec![("kind", Edn::Keyword(kind)), ("value", value)])
    }
}
