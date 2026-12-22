//! Turns the reader's forms into a model, and checks every rule that needs no
//! knowledge of GTK.
//!
//! The analyzer collects every error it finds instead of stopping at the
//! first. Functions that analyze a form report its problems and return
//! `None` if there is nothing useful left to work with.
//!
//! Errors about references (ids) are only reported once the structure of the
//! file is clean, so that one mistake does not cause a cascade of others.

mod items;
mod menu;
mod object;
mod options;
mod shorthand;
mod tag;
mod value;

use std::collections::BTreeMap;

use crate::ast::{Node, NodeKind, Span};
use crate::error::{AttributeOwner, Error, ErrorKind, Expected, Form, Found, Place};
use crate::model::{Attribute, Model, Using};
use crate::suggest;
use items::Items;

/// Analyzes the forms the reader produced from `source`. Returns the model,
/// or every error in source order.
pub fn analyze(forms: &[Node], source: &str) -> Result<Model, Vec<Error>> {
    let mut analyzer = Analyzer {
        source,
        errors: Vec::new(),
        documents: vec![Document::default()],
        current: 0,
        first_content: None,
        using_failed: false,
    };
    let model = analyzer.top_level(forms);
    analyzer.check_gtk_is_declared(&model);
    if analyzer.errors.is_empty() {
        analyzer.check_references();
    }

    let mut errors = analyzer.errors;
    if errors.is_empty() {
        Ok(model)
    } else {
        errors.sort_by_key(|error| error.span.start.offset);
        Err(errors)
    }
}

/// How a binding refers to the template being defined.
const TEMPLATE_ID: &str = "template";

struct Analyzer<'a> {
    source: &'a str,
    errors: Vec<Error>,
    documents: Vec<Document>,
    /// The index of the document being analyzed.
    current: usize,
    /// The first form that needs GTK, to point at if GTK was not declared.
    first_content: Option<Span>,
    using_failed: bool,
}

/// A set of ids. The file is one document; so is each nested template.
#[derive(Default)]
struct Document {
    ids: BTreeMap<String, Span>,
    references: Vec<(String, Span)>,
    is_template: bool,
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

// --- Reporting and ids -----------------------------------------------------

impl<'a> Analyzer<'a> {
    fn report(&mut self, kind: ErrorKind, span: Span) {
        self.errors.push(Error { kind, span });
    }

    fn unexpected(&mut self, found: impl Into<Found>, place: Place, span: Span) {
        let found = found.into();
        self.report(ErrorKind::UnexpectedForm { found, place }, span);
    }

    fn define_id(&mut self, id: &str, span: Span) {
        let ids = &mut self.documents[self.current].ids;
        if let Some(&first) = ids.get(id) {
            let id = id.to_string();
            self.report(ErrorKind::DuplicateId { id, first }, span);
        } else {
            ids.insert(id.to_string(), span);
        }
    }

    fn refer_to_id(&mut self, id: &str, span: Span) {
        self.documents[self.current]
            .references
            .push((id.to_string(), span));
    }

    /// Takes the value of the keyword `key` from the front of `items`,
    /// reporting it if there is none.
    fn value_of<'n>(&mut self, key: &Node, name: &str, items: &mut Items<'n>) -> Option<&'n Node> {
        let value = items.next_value();
        if value.is_none() {
            let keyword = name.to_string();
            self.report(ErrorKind::MissingValue { keyword }, key.span);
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

    // --- The top level of a file -------------------------------------------

    fn top_level(&mut self, forms: &[Node]) -> Model {
        let mut model = Model::default();
        for node in forms {
            match &node.kind {
                NodeKind::List(items) => self.top_level_list(&mut model, node, items),
                _ => self.unexpected(node, Place::TopLevel, node.span),
            }
        }
        model
    }

    fn top_level_list(&mut self, model: &mut Model, node: &Node, items: &[Node]) {
        match head(items) {
            Head::Empty => self.report(ErrorKind::EmptyList, node.span),
            Head::Invalid(found) => self.report(ErrorKind::InvalidListHead { found }, node.span),
            Head::Keyword(_) => self.unexpected(Found::Relation, Place::TopLevel, node.span),
            Head::Special(Form::Using) => match self.using(node, &items[1..]) {
                Some(using) => model.usings.push(using),
                None => self.using_failed = true,
            },
            Head::Special(Form::Template) => {
                self.note_content(node);
                self.file_template(model, node, &items[1..]);
            }
            Head::Special(Form::Menu) => {
                self.note_content(node);
                let menu = self.menu(node, &items[1..]);
                model.menus.extend(menu);
            }
            Head::Special(
                form @ (Form::On
                | Form::Tag
                | Form::Translate
                | Form::Bind
                | Form::Margins
                | Form::Setters
                | Form::Styles),
            ) => self.report(ErrorKind::MisplacedForm(form), node.span),
            Head::Name(name_node, name) => {
                self.note_content(node);
                let object = self.object(node, name_node, name, &items[1..]);
                model.objects.push(object);
            }
        }
    }

    fn using(&mut self, node: &Node, args: &[Node]) -> Option<Using> {
        if let [library, version] = args
            && let Some(library) = library.as_symbol()
            && let NodeKind::Integer(_) | NodeKind::Float(_) = version.kind
        {
            return Some(Using {
                library: library.to_string(),
                version: version.span.text(self.source).to_string(),
                span: node.span,
            });
        }
        self.report(ErrorKind::MalformedForm(Form::Using), node.span);
        None
    }

    fn file_template(&mut self, model: &mut Model, node: &Node, args: &[Node]) {
        if let Some(template) = &model.template {
            let first = template.span;
            self.report(ErrorKind::MultipleTemplates { first }, node.span);
            return;
        }
        self.documents[self.current].is_template = true;
        model.template = self.template(node, args);
    }

    fn note_content(&mut self, node: &Node) {
        self.first_content.get_or_insert(node.span);
    }

    // --- Checks on the whole file ------------------------------------------

    /// A file that has objects must say which GTK it is for. Nothing is
    /// reported if a `using` form was broken, because that is the real problem.
    fn check_gtk_is_declared(&mut self, model: &Model) {
        if let Some(span) = self.first_content
            && !self.using_failed
            && !model.usings.iter().any(|using| using.library == "Gtk")
        {
            self.report(ErrorKind::MissingUsing { library: "Gtk" }, span);
        }
    }

    /// Checks that the ids that are used have been defined.
    fn check_references(&mut self) {
        for document in &self.documents {
            let known = || {
                let template = document.is_template.then_some(TEMPLATE_ID);
                document.ids.keys().map(String::as_str).chain(template)
            };
            for (name, span) in &document.references {
                if !known().any(|id| id == name) {
                    self.errors.push(Error {
                        kind: ErrorKind::UnknownId {
                            name: name.clone(),
                            suggestion: suggest::closest(name, known()).map(str::to_string),
                        },
                        span: *span,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
