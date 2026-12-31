//! Turns the reader's forms into a model, and checks every rule that needs no
//! knowledge of GTK.
//!
//! The analyzer collects every error it finds instead of stopping at the
//! first. Functions that analyze a form report its problems and return
//! `None` if there is nothing useful left to work with.
//!
//! Errors about references (ids) are only reported once the structure of the
//! file is clean, so that one mistake does not cause a cascade of others.

mod accessibility;
mod condition;
mod expression;
mod ids;
mod items;
mod list_item;
mod mark;
mod menu;
mod names;
mod object;
mod offsets;
mod options;
mod response;
mod setter;
mod shorthand;
mod size_group;
mod strings;
mod tag;
mod target;
mod top_level;
mod value;
mod widgets;

use crate::ast::{Node, NodeKind, Span};
use crate::error::{AttributeOwner, Error, ErrorKind, Expected, Found, Place};
use crate::model::{
    Attribute, Body, Model, Scalar, ScalarKind, Tag, TagContent, Text, TypeName, Using,
};
use crate::suggest;
use crate::syntax::Form;
use condition::CONDITION_FORMS;
use ids::Document;
use items::Items;
use names::{is_lowercase_name, split_property, type_name, with_dot};
use std::collections::BTreeMap;
use target::TARGET_PROPERTY;

/// Analyzes the forms the reader produced from `source`. Returns the model,
/// or every error in source order.
pub fn analyze(forms: &[Node], source: &str) -> Result<Model, Vec<Error>> {
    let mut analyzer = Analyzer::new(source);
    let mut model = analyzer.top_level(forms);
    for using in &mut model.usings {
        using.is_used = analyzer.libraries.contains_key(&using.library);
    }
    analyzer.check_libraries_are_declared(&model);
    if analyzer.errors.is_empty() {
        analyzer.check_references();
        analyzer.errors.extend(size_group::nested_widgets(&model));
    }

    let mut errors = analyzer.errors;
    if errors.is_empty() {
        Ok(model)
    } else {
        errors.sort_by_key(|error| error.span.start.offset);
        Err(errors)
    }
}

/// The libraries that `forms` declare, for a file with errors, which has no
/// model.
pub fn declared_libraries(forms: &[Node], source: &str) -> Vec<Using> {
    let mut analyzer = Analyzer::new(source);
    let lists = forms.iter().filter_map(|node| match &node.kind {
        NodeKind::List(items) => Some((node, items)),
        _ => None,
    });
    lists
        .filter(|(_, items)| matches!(head(items), Head::Special(Form::Using)))
        .filter_map(|(node, items)| analyzer.using(node, &items[1..]))
        .collect()
}

struct Analyzer<'a> {
    source: &'a str,
    errors: Vec<Error>,
    documents: Vec<Document>,
    /// The index of the document being analyzed.
    current: usize,
    /// The libraries the file needs, and where each is first needed, to point
    /// at if it was not declared.
    libraries: BTreeMap<String, Span>,
    using_failed: bool,
}

/// The parts of a list form: its first item and the rest.
enum Head<'a> {
    Empty,
    /// A relation, like `(:top ...)`.
    Keyword(&'a str),
    Special(Form),
    Name(&'a Node, &'a str),
    Invalid(Found),
}

fn head(items: &[Node]) -> Head<'_> {
    let Some(first) = items.first() else {
        return Head::Empty;
    };
    match &first.kind {
        NodeKind::Keyword(name) => Head::Keyword(name),
        NodeKind::Symbol(name) => match Form::from_name(name) {
            Some(form) => Head::Special(form),
            None => Head::Name(first, name),
        },
        _ => Head::Invalid(first.into()),
    }
}

/// Whether `node` is text for people: a string or a `(_ "text")` form.
fn is_label(node: &Node) -> bool {
    node.as_string().is_some() || node.head_symbol() == Some(Form::Translate.name())
}

/// The name in `value` and the closest of `choices`, if it is none of them.
fn unknown_choice(
    value: &Node,
    choices: &[&'static str],
) -> Option<(String, Option<&'static str>)> {
    let name = value.as_symbol().filter(|name| !choices.contains(name))?;
    let suggestion = suggest::closest(name, choices.iter().copied());
    Some((name.to_string(), suggestion))
}

/// The attribute `name` of a tag that the source does not spell out.
fn attribute(name: &str, value: Scalar) -> Attribute<Scalar> {
    let span = value.span;
    Attribute {
        name: name.to_string(),
        value,
        name_span: span,
        span,
    }
}

/// A tag for a named value: `(tag element :name name value)`.
fn named_tag(element: &str, named: Attribute<Text>) -> Tag {
    Tag {
        name: element.to_string(),
        attributes: vec![attribute(
            "name",
            Scalar::symbol(&named.name, named.name_span),
        )],
        content: vec![TagContent::Text(named.value)],
        span: named.span,
    }
}

/// The content of the tag `name`, which several forms of one object add to. The
/// first of them, at `span`, creates it.
fn shared_tag<'b>(body: &'b mut Body, name: &str, span: Span) -> &'b mut Vec<TagContent> {
    let position = body.tags.iter().position(|tag| tag.name == name);
    let position = position.unwrap_or_else(|| {
        body.tags.push(Tag::new(name, vec![], span));
        body.tags.len() - 1
    });
    &mut body.tags[position].content
}

// --- Reporting -------------------------------------------------------------

impl<'a> Analyzer<'a> {
    fn new(source: &'a str) -> Analyzer<'a> {
        Analyzer {
            source,
            errors: Vec::new(),
            documents: vec![Document::default()],
            current: 0,
            libraries: BTreeMap::new(),
            using_failed: false,
        }
    }

    fn report(&mut self, kind: ErrorKind, span: Span) {
        self.errors.push(Error { kind, span });
    }

    /// Reports `form` if there is nothing in it. Returns whether it did.
    fn reject_empty(&mut self, form: Form, node: &Node, args: &[Node]) -> bool {
        if args.is_empty() {
            self.report(ErrorKind::MalformedForm(form), node.span);
        }
        args.is_empty()
    }

    fn unexpected(&mut self, found: impl Into<Found>, place: Place, span: Span) {
        let found = found.into();
        self.report(ErrorKind::UnexpectedForm { found, place }, span);
    }

    /// Notes that the file needs `library`. Only the first place is kept.
    fn need_library(&mut self, library: &str, span: Span) {
        self.libraries.entry(library.to_string()).or_insert(span);
    }

    /// Notes the library that `name` comes from, if it comes from one.
    fn need_library_of(&mut self, name: &TypeName) {
        if let Some(library) = &name.library {
            self.need_library(library, name.span);
        }
    }

    /// Reads the name of an existing type and notes the library it comes from,
    /// or reports the name as invalid.
    fn existing_type(&mut self, name: &str, span: Span) -> Option<TypeName> {
        let type_name = type_name(name, span);
        match &type_name {
            Some(type_name) => self.need_library_of(type_name),
            None => {
                let suggestions = with_dot(name, span).into_iter().collect();
                let name = name.to_string();
                let kind = ErrorKind::InvalidTypeName {
                    name,
                    suggestions,
                    guess: None,
                };
                self.report(kind, span);
            }
        }
        type_name
    }

    /// Reports a list that starts with a misspelt form, like `(string "a")`.
    /// `forms` are those that can be meant here. Returns whether it did. What is
    /// in the list belongs to the form that was meant, so there is nothing else
    /// to say about it.
    fn reject_misspelt(&mut self, items: &[Node], forms: &[&'static str]) -> bool {
        let Head::Name(node, name) = head(items) else {
            return false;
        };
        let is_form = name == Form::Translate.name() || is_lowercase_name(name);
        let suggestion = suggest::closest(name, forms.iter().copied());
        let Some(suggestion) = suggestion.filter(|_| is_form) else {
            return false;
        };
        // the libraries it declares are not known
        self.using_failed |= suggestion == Form::Using.name();
        let name = name.to_string();
        self.report(ErrorKind::UnknownForm { name, suggestion }, node.span);
        true
    }

    /// Like [`Analyzer::reject_misspelt`], outside of menus and conditions, which
    /// have forms of their own.
    fn reject_misspelt_form(&mut self, items: &[Node]) -> bool {
        let forms = Form::ALL
            .into_iter()
            .filter(|form| !CONDITION_FORMS.contains(form));
        let names: Vec<&str> = forms.map(Form::name).collect();
        self.reject_misspelt(items, &names)
    }

    /// Reports `object.property`, which other languages use for a property of an
    /// object. Returns whether `name` is written like that.
    fn reject_dotted(&mut self, name: &str, span: Span) -> bool {
        let Some((object, property)) = split_property(name) else {
            return false;
        };
        self.report(
            ErrorKind::DottedProperty {
                object: object.to_string(),
                property: property.to_string(),
            },
            span,
        );
        true
    }

    /// Takes the value of the keyword `key` from the front of `items`,
    /// reporting it if there is none. `expected` is only used to say what is
    /// missing. `nil` is not a value of anything.
    fn value_of<'n>(
        &mut self,
        key: &Node,
        name: &str,
        expected: Option<Expected>,
        items: &mut Items<'n>,
    ) -> Option<&'n Node> {
        let value = items.next_value();
        if value.is_none() {
            let keyword = name.to_string();
            // a type or a number is not written like a keyword by mistake
            let is_name = matches!(
                expected,
                None | Some(Expected::Symbol | Expected::Scalar | Expected::Text)
            );
            let kind = match items.next_lone_keyword().filter(|_| is_name) {
                Some(found) => ErrorKind::KeywordAsValue {
                    keyword,
                    found: found.to_string(),
                },
                None => ErrorKind::MissingValue { keyword, expected },
            };
            self.report(kind, key.span);
        }
        if let Some(nil) = value.filter(|value| value.kind == NodeKind::Nil) {
            self.report(ErrorKind::NilValue, nil.span);
            return None;
        }
        value
    }

    fn wrong_value(&mut self, keyword: &str, expected: Expected, value: &Node) {
        self.report(
            ErrorKind::WrongValueType {
                keyword: keyword.to_string(),
                expected,
                found: value.into(),
            },
            value.span,
        );
    }

    /// Takes the value of a keyword that needs a symbol. `expected` says what
    /// the symbol stands for.
    fn symbol_value<'n>(
        &mut self,
        key: &Node,
        name: &str,
        expected: Expected,
        items: &mut Items<'n>,
    ) -> Option<(&'n str, Span)> {
        let value = self.value_of(key, name, Some(expected), items)?;
        let symbol = value.as_symbol();
        if symbol.is_none() {
            self.wrong_value(name, expected, value);
        }
        Some((symbol?, value.span))
    }

    /// Reports `value` if it is an integer that does not fit in the 32 bits
    /// GTK reads it into, which would turn it into another number.
    fn fits_int32(&mut self, value: &Scalar, is_target: bool) -> bool {
        let fits = match value.kind {
            ScalarKind::Integer(number) => i32::try_from(number).is_ok(),
            _ => true,
        };
        if !fits {
            self.report(ErrorKind::NotInt32 { is_target }, value.span);
        }
        fits
    }

    /// Reads the attribute `key`, taking its value from the front of `items`.
    /// The value is a scalar or a `(_ "text")` form.
    fn text_attribute(
        &mut self,
        key: &Node,
        name: &str,
        items: &mut Items,
    ) -> Option<Attribute<Text>> {
        let value_node = self.value_of(key, name, Some(Expected::Text), items)?;
        let Some(value) = self.text(value_node) else {
            self.wrong_value(name, Expected::Text, value_node);
            return None;
        };
        Some(Attribute {
            name: name.to_string(),
            value: value?,
            name_span: key.span,
            span: key.span.to(value_node.span),
        })
    }

    /// Reads the `:property value` pairs of a form that sets properties.
    fn property_list(&mut self, args: &[Node], form: Form) -> Vec<Attribute<Text>> {
        let mut attributes = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            match item.as_keyword() {
                Some(name) => {
                    let attribute = if name == TARGET_PROPERTY {
                        self.target_attribute(item, name, &mut items)
                    } else {
                        self.text_attribute(item, name, &mut items)
                    };
                    if let Some(attribute) = attribute {
                        self.add_attribute(&mut attributes, attribute, AttributeOwner::Form(form));
                    }
                }
                None => self.unexpected(item, Place::Options(form), item.span),
            }
        }
        attributes
    }

    /// Adds `attribute`, or reports it if there already is one of that name.
    fn add_attribute<V>(
        &mut self,
        attributes: &mut Vec<Attribute<V>>,
        attribute: Attribute<V>,
        owner: AttributeOwner,
    ) {
        match attributes.iter().find(|a| a.name == attribute.name) {
            Some(existing) => {
                let first = existing.name_span;
                self.report(
                    ErrorKind::DuplicateAttribute {
                        name: attribute.name,
                        first,
                        owner,
                    },
                    attribute.name_span,
                );
            }
            None => attributes.push(attribute),
        }
    }

    // --- Checks on the whole file ------------------------------------------

    /// Every library that is used must be declared. Nothing is reported if a
    /// `using` form was broken, because that may be the real problem.
    fn check_libraries_are_declared(&mut self, model: &Model) {
        if self.using_failed {
            return;
        }
        for (library, &span) in &self.libraries {
            let mut declared = model.usings.iter().map(|using| &using.library);
            if declared.clone().any(|declared| declared == library) {
                continue;
            }
            let library = library.clone();
            let kind = match declared.find(|declared| declared.eq_ignore_ascii_case(&library)) {
                Some(declared) => ErrorKind::MisspeltLibrary {
                    library,
                    declared: declared.clone(),
                },
                None => ErrorKind::MissingUsing { library },
            };
            self.errors.push(Error { kind, span });
        }
    }
}

#[cfg(test)]
mod tests;
