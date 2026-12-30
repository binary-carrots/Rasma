//! `(condition ...)`: when a breakpoint applies.
//!
//! GTK reads a condition as one string, like `max-width: 500sp`, and only
//! complains about a bad one when the application runs. So the parts are
//! written separately, checked here, and then joined into that string.

use crate::ast::{Node, NodeKind, Span};
use crate::error::{ErrorKind, Place};
use crate::model::{Body, Scalar, ScalarKind, Tag, TagContent, Text};
use crate::suggest;
use crate::syntax::Form;

use super::items::Items;
use super::{Analyzer, Head, head};

/// The name of the element, and of the property that cannot be used instead.
pub const CONDITION: &str = "condition";

/// The forms that only mean something inside a condition.
pub const CONDITION_FORMS: [Form; 2] = [Form::And, Form::Or];

const LENGTHS: [&str; 4] = ["min-width", "max-width", "min-height", "max-height"];
const RATIOS: [&str; 2] = ["min-aspect-ratio", "max-aspect-ratio"];
const UNITS: [&str; 3] = ["sp", "px", "pt"];

/// One part of a condition. It has no text if something is wrong with it,
/// which has been reported by then.
struct Test {
    text: Option<String>,
    span: Span,
}

/// The text of every test, or `None` if one of them is wrong.
fn texts(tests: Vec<Test>) -> Option<Vec<String>> {
    tests.into_iter().map(|test| test.text).collect()
}

/// Digits, with or without a fraction.
fn is_decimal(text: &str) -> bool {
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    match text.split_once('.') {
        Some((whole, fraction)) => is_digits(whole) && is_digits(fraction),
        None => is_digits(text),
    }
}

/// Reads a length: `500sp`, or a plain number of pixels. The result always has
/// a unit, because GTK cannot read a plain number before a `)`.
fn length(node: &Node) -> Option<String> {
    match &node.kind {
        NodeKind::Integer(number) if *number >= 0 => Some(format!("{number}px")),
        NodeKind::Float(number) if number.is_sign_positive() => Some(format!("{number}px")),
        NodeKind::Symbol(text) => UNITS
            .iter()
            .find_map(|unit| text.strip_suffix(unit))
            .filter(|number| is_decimal(number))
            .map(|_| text.clone()),
        _ => None,
    }
}

/// Reads a ratio of width to height: `4/3`, or a whole number. The result
/// always has both sides, because GTK can only read a plain number at the end.
fn ratio(node: &Node) -> Option<String> {
    let is_side = |text: &str| text.parse::<i32>().is_ok_and(|side| side > 0);
    let text = match &node.kind {
        NodeKind::Integer(number) => format!("{number}/1"),
        NodeKind::Symbol(text) => text.clone(),
        _ => return None,
    };
    let (width, height) = text.split_once('/')?;
    (is_side(width) && is_side(height)).then_some(text)
}

impl Analyzer<'_> {
    /// `(condition :max-width 500sp)` becomes a `<condition>` element.
    pub(super) fn condition(&mut self, body: &mut Body, node: &Node, args: &[Node]) {
        if let Some(existing) = body.tags.iter().find(|tag| tag.name == CONDITION) {
            let first = existing.span;
            self.report(ErrorKind::MultipleConditions { first }, node.span);
            return;
        }
        let tests = self.tests(Form::Condition, args);
        if tests.is_empty() {
            self.report(ErrorKind::MalformedForm(Form::Condition), node.span);
            return;
        }
        let spans: Vec<Span> = tests.iter().map(|test| test.span).collect();
        let Some(texts) = texts(tests) else {
            return;
        };
        if let Some(&second) = spans.get(1) {
            self.report(ErrorKind::UngroupedTests, second);
            return;
        }
        body.tags.push(Tag {
            name: CONDITION.to_string(),
            attributes: vec![],
            content: vec![TagContent::Text(Text::Scalar(Scalar {
                kind: ScalarKind::String(texts.concat()),
                span: spans[0],
            }))],
            span: node.span,
        });
    }

    /// Reads the arguments of a `condition`, an `and` or an `or`.
    fn tests(&mut self, form: Form, args: &[Node]) -> Vec<Test> {
        let mut tests = Vec::new();
        let mut names: Vec<(&str, Span)> = Vec::new();
        let mut items = Items::new(args);
        while let Some(item) = items.next() {
            let test = match &item.kind {
                NodeKind::Keyword(name) => {
                    let mut test = self.test(form, item, name, &mut items);
                    if let Some(&(_, first)) = names.iter().find(|(known, _)| known == name) {
                        let name = format!(":{name}");
                        self.report(ErrorKind::DuplicateOption { form, name, first }, item.span);
                        test.text = None;
                    }
                    names.push((name, item.span));
                    test
                }
                NodeKind::List(list) => {
                    let text = self.group(item, list);
                    Test {
                        // a group inside a group needs its parentheses
                        text: match form {
                            Form::Condition => text,
                            _ => text.map(|text| format!("({text})")),
                        },
                        span: item.span,
                    }
                }
                _ => {
                    self.unexpected(item, Place::Condition, item.span);
                    Test {
                        text: None,
                        span: item.span,
                    }
                }
            };
            tests.push(test);
        }
        tests
    }

    /// Reads `:max-width 500sp`, taking the value from the front of `items`.
    fn test(&mut self, form: Form, key: &Node, name: &str, items: &mut Items) -> Test {
        let is_ratio = RATIOS.contains(&name);
        if !is_ratio && !LENGTHS.contains(&name) {
            let allowed = [&LENGTHS[..], &RATIOS[..]].concat();
            self.report(
                ErrorKind::UnknownOption {
                    form,
                    option: name.to_string(),
                    suggestion: suggest::closest(name, allowed.iter().copied()),
                    allowed,
                },
                key.span,
            );
            // its value is not a mistake of its own
            items.next_value();
            return Test {
                text: None,
                span: key.span,
            };
        }
        let Some(value) = self.value_of(key, name, None, items) else {
            return Test {
                text: None,
                span: key.span,
            };
        };
        let text = if is_ratio {
            ratio(value)
        } else {
            length(value)
        };
        if text.is_none() {
            let name = name.to_string();
            self.report(ErrorKind::InvalidTestValue { name, is_ratio }, value.span);
        }
        Test {
            text: text.map(|text| format!("{name}: {text}")),
            span: key.span.to(value.span),
        }
    }

    /// Reads `(and ...)` or `(or ...)`, which hold two or more tests.
    fn group(&mut self, node: &Node, list: &[Node]) -> Option<String> {
        let form = match head(list) {
            Head::Special(form) if CONDITION_FORMS.contains(&form) => form,
            Head::Special(form) => {
                self.report(ErrorKind::MisplacedForm(form), node.span);
                return None;
            }
            _ => {
                if !self.reject_misspelt(list, &CONDITION_FORMS.map(Form::name)) {
                    self.unexpected(node, Place::Condition, node.span);
                }
                return None;
            }
        };
        let tests = self.tests(form, &list[1..]);
        let count = tests.len();
        let texts = texts(tests)?;
        if count < 2 {
            self.report(ErrorKind::MalformedForm(form), node.span);
            return None;
        }
        Some(texts.join(&format!(" {} ", form.name())))
    }
}
