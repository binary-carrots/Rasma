//! Prints the model as EDN, for `--model` and the tests.

use super::{
    Attribute, Body, Expression, Menu, MenuChild, MenuGroup, Model, Object, Property, Relation,
    ReturnType, Scalar, ScalarKind, Signal, Tag, TagContent, Template, Text, Using, Value,
};
use crate::edn::Edn;

impl Model {
    /// The model as EDN text without spans, to make it easy to read.
    pub fn to_edn_text(&self) -> String {
        Edn::Map(vec![
            ("usings", list(&self.usings, Using::to_edn)),
            (
                "translation-domain",
                optional_string(self.translation_domain.as_ref().map(|d| d.name.as_str())),
            ),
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

impl Object {
    pub(crate) fn to_edn(&self) -> Edn {
        let mut entries = vec![
            ("kind", Edn::Keyword("object")),
            (
                "library",
                optional_string(self.type_name.library.as_deref()),
            ),
            ("type", string(&self.type_name.name)),
        ];
        entries.extend(self.body.to_entries());
        Edn::Map(entries)
    }
}

impl Template {
    fn to_edn(&self) -> Edn {
        let extends = self.extends.as_ref().map_or(Edn::Nil, |parent| {
            Edn::Map(vec![
                ("library", optional_string(parent.library.as_deref())),
                ("type", string(&parent.name)),
            ])
        });
        let mut entries = vec![
            ("kind", Edn::Keyword("template")),
            ("library", optional_string(self.name.library.as_deref())),
            ("name", string(&self.name.name)),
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
            (
                "id",
                optional_string(self.id.as_ref().map(|id| id.name.as_str())),
            ),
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
                ("sync-create", Edn::Boolean(binding.sync_create)),
                ("inverted", Edn::Boolean(binding.inverted)),
                ("bidirectional", Edn::Boolean(binding.bidirectional)),
            ]),
            Value::ExpressionBinding(expression) => Edn::Map(vec![
                ("kind", Edn::Keyword("expression-binding")),
                ("expression", expression.to_edn()),
            ]),
            Value::Expression(expression) => expression.to_edn(),
            Value::Object(object) => object.to_edn(),
            Value::Menu(menu) => menu.to_edn(),
        }
    }
}

impl Expression {
    fn to_edn(&self) -> Edn {
        match self {
            Expression::Object(id) => Edn::Map(vec![
                ("kind", Edn::Keyword("object-id")),
                ("id", string(id)),
            ]),
            Expression::This => Edn::Map(vec![("kind", Edn::Keyword("this"))]),
            Expression::Constant(text) => Edn::Map(vec![
                ("kind", Edn::Keyword("constant")),
                ("value", text.to_edn()),
            ]),
            Expression::Try(attempts) => Edn::Map(vec![
                ("kind", Edn::Keyword("try")),
                ("attempts", list(attempts, Expression::to_edn)),
            ]),
            Expression::Closure(closure) => {
                let (library, name) = match &closure.returns {
                    ReturnType::Basic(basic) => (None, basic.name()),
                    ReturnType::Class(class) => (class.library.as_deref(), &*class.name),
                };
                Edn::Map(vec![
                    ("kind", Edn::Keyword("closure")),
                    ("function", string(&closure.function)),
                    ("library", optional_string(library)),
                    ("returns", string(name)),
                    ("arguments", list(&closure.arguments, Expression::to_edn)),
                ])
            }
            Expression::Lookup(lookup) => {
                let source_type = lookup.source_type.as_ref();
                Edn::Map(vec![
                    ("kind", Edn::Keyword("lookup")),
                    ("property", string(&lookup.property)),
                    (
                        "library",
                        optional_string(source_type.and_then(|t| t.library.as_deref())),
                    ),
                    ("type", optional_string(source_type.map(|t| &*t.name))),
                    ("source", lookup.source.to_edn()),
                ])
            }
        }
    }
}

impl Text {
    fn to_edn(&self) -> Edn {
        match self {
            Text::Scalar(scalar) => scalar.to_edn(),
            Text::Target(scalar) => Edn::Map(vec![
                ("kind", Edn::Keyword("target")),
                ("value", scalar.to_edn()),
            ]),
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
