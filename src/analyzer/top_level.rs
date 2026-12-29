//! The top level of a file: `using`, the template, menus and objects.

use crate::ast::{Node, NodeKind};
use crate::error::{ErrorKind, Found, Place};
use crate::model::{Model, Using};
use crate::syntax::Form;

use super::{Analyzer, Head, head};

impl Analyzer<'_> {
    pub(super) fn top_level(&mut self, forms: &[Node]) -> Model {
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
                Some(using) => self.add_using(model, using),
                None => self.using_failed = true,
            },
            Head::Special(Form::Template) => {
                self.need_library("Gtk", node.span);
                self.file_template(model, node, &items[1..]);
            }
            Head::Special(Form::Menu) => {
                self.need_library("Gtk", node.span);
                let menu = self.top_level_menu(node, &items[1..]);
                model.menus.push(menu);
            }
            Head::Special(
                form @ (Form::On
                | Form::Tag
                | Form::Translate
                | Form::Bind
                | Form::Lookup
                | Form::Try
                | Form::Closure
                | Form::Margins
                | Form::Layout
                | Form::Accessibility
                | Form::Set
                | Form::Response
                | Form::Condition
                | Form::And
                | Form::Or
                | Form::Widgets
                | Form::Strings
                | Form::Styles),
            ) => self.report(ErrorKind::MisplacedForm(form), node.span),
            Head::Name(name_node, name) => {
                self.need_library("Gtk", node.span);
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

    fn add_using(&mut self, model: &mut Model, using: Using) {
        match model.usings.iter().find(|u| u.library == using.library) {
            Some(existing) => {
                self.report(
                    ErrorKind::DuplicateUsing {
                        library: using.library,
                        first: existing.span,
                    },
                    using.span,
                );
            }
            None => {
                if using.library == "Gtk" && using.version != "4.0" {
                    self.report(
                        ErrorKind::UnsupportedGtkVersion {
                            version: using.version.clone(),
                        },
                        using.span,
                    );
                }
                model.usings.push(using)
            }
        }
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
}
