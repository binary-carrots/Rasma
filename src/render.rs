//! Turns errors and the source text into messages for people to read.

use std::collections::BTreeSet;

use crate::ast::Span;
use crate::error::{
    AttributeOwner, Error, ErrorKind, Expected, FloatProblem, Found, FoundValue, Guess,
    KeywordProblem, Place, PropertyType, Suspect, Usage,
};
use crate::gir::LoadError;
use crate::syntax::{Collection, Form, TEMPLATE_ID, THIS_ID, Unsupported};
use crate::warning::{Warning, WarningKind};

const WIDTH: usize = 80;

#[derive(Debug, Clone, Copy, Default)]
pub struct RenderOptions<'a> {
    /// A name to show in each header.
    pub file: Option<&'a str>,
    /// Show at most this many. `None` shows all.
    pub max: Option<usize>,
    /// Extra text for the line that says how many were not shown.
    pub more: Option<&'a str>,
}

/// Renders `errors`, one after the other. `source` is the text they are about.
pub fn render_errors(errors: &[Error], source: &str, options: &RenderOptions) -> String {
    render_all(errors, "more error", options, |error| {
        render_error(error, source, options.file)
    })
}

/// Like [`render_errors`], and says at the end how to hide the warnings.
pub fn render_warnings(warnings: &[Warning], source: &str, options: &RenderOptions) -> String {
    let text = render_all(warnings, "more warning", options, |warning| {
        let message = describe_warning(warning, source);
        render_message(message, source, options.file)
    });
    let codes: BTreeSet<&str> = warnings.iter().map(|w| w.kind.code()).collect();
    let codes: Vec<String> = codes
        .iter()
        .map(|code| format!("`--hide {code}`"))
        .collect();
    format!(
        "{text}\n\n{}",
        wrap(&format!(
            "The file was compiled. To hide these warnings, use {}.",
            join_and(&codes)
        ))
    )
}

fn render_all<T>(
    items: &[T],
    noun: &str,
    options: &RenderOptions,
    render: impl Fn(&T) -> String,
) -> String {
    let shown = options.max.unwrap_or(items.len()).min(items.len());
    let hidden = items.len() - shown;
    let mut parts: Vec<String> = items[..shown].iter().map(render).collect();
    if hidden > 0 {
        let more = options.more.map(|m| format!(" {m}")).unwrap_or_default();
        parts.push(format!("... and {} not shown.{more}", plural(hidden, noun)));
    }
    parts.join("\n\n")
}

pub fn render_error(error: &Error, source: &str, file: Option<&str>) -> String {
    render_message(describe(error), source, file)
}

fn render_message(message: Message, source: &str, file: Option<&str>) -> String {
    let lines = source_lines(source);
    let mut parts = vec![header(&message.title, file)];
    parts.extend(message.parts.into_iter().map(|part| match part {
        Part::Text(text) => wrap(&text),
        Part::Excerpt(span) => excerpt(&lines, span),
    }));
    parts.join("\n\n")
}

/// Breaks `text` into lines that fit in the width of a message. Code between
/// backticks stays on one line, so that it can be copied.
fn wrap(text: &str) -> String {
    let lines: Vec<String> = text.split('\n').map(wrap_line).collect();
    lines.join("\n")
}

fn wrap_line(text: &str) -> String {
    let mut out = String::new();
    let mut column = 0;
    let mut in_code = false;
    // the pieces that cannot be broken
    let pieces = text.split(|c| {
        in_code ^= c == '`';
        c == ' ' && !in_code
    });
    for piece in pieces {
        let width = piece.chars().count();
        if column > 0 && column + 1 + width > WIDTH {
            out.push('\n');
            column = 0;
        } else if column > 0 {
            out.push(' ');
            column += 1;
        }
        out.push_str(piece);
        column += width;
    }
    out
}

pub fn plural(count: usize, noun: &str) -> String {
    let ending = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{ending}")
}

/// Splits on the same line breaks the reader counts: `\n`, `\r\n` and `\r`.
fn source_lines(source: &str) -> Vec<&str> {
    source
        .split('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
        .collect()
}

fn header(title: &str, file: Option<&str>) -> String {
    let left = format!("-- {title} ");
    let right = file.map(|file| format!(" {file}")).unwrap_or_default();
    let used = left.chars().count() + right.chars().count();
    let dashes = "-".repeat(WIDTH.saturating_sub(used).max(3));
    format!("{left}{dashes}{right}")
}

/// Shows the source line a span starts on, with carets under the span. A span
/// that continues on later lines is underlined to the end of its first line.
/// Tabs are copied into the padding, so that the carets stay under the right
/// characters.
fn excerpt(lines: &[&str], span: Span) -> String {
    let Span { start, end } = span;
    let line = lines.get(start.line - 1).copied().unwrap_or_default();
    let end_column = if end.line == start.line {
        end.column
    } else {
        line.chars().count() + 1
    };
    let padding: String = line
        .chars()
        .take(start.column - 1)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let carets = "^".repeat(end_column.saturating_sub(start.column).max(1));
    let gutter = format!("{}| ", start.line);
    let blank_gutter = " ".repeat(gutter.len());
    format!("{gutter}{line}\n{blank_gutter}{padding}{carets}")
}

struct Message {
    title: String,
    parts: Vec<Part>,
}

enum Part {
    Text(String),
    Excerpt(Span),
}

impl Message {
    fn new(title: impl Into<String>) -> Message {
        Message {
            title: title.into(),
            parts: Vec::new(),
        }
    }

    fn text(mut self, text: impl Into<String>) -> Message {
        self.parts.push(Part::Text(text.into()));
        self
    }

    fn excerpt(mut self, span: Span) -> Message {
        self.parts.push(Part::Excerpt(span));
        self
    }

    fn did_you_mean(self, suggestion: Option<String>) -> Message {
        match suggestion {
            Some(suggestion) => self.text(format!("Did you mean `{suggestion}`?")),
            None => self,
        }
    }
}

fn unclosed_collection(collection: Collection, suspect: Option<Suspect>, span: Span) -> Message {
    let name = collection.name();
    let opener = collection.opener();
    let closer = collection.closer();
    let message = Message::new(format!("UNCLOSED {}", name.to_uppercase()))
        .text(format!(
            "I found the start of a {name}, but I never found the closing `{closer}`:"
        ))
        .excerpt(span);
    match suspect {
        None => message.text(format!(
            "Every `{opener}` needs a matching `{closer}` after it. \
             Check where this {name} should end."
        )),
        Some(suspect) if suspect.opener == span => message.text(format!(
            "The indentation suggests that it should have ended on line {}.",
            suspect.last_line
        )),
        Some(suspect) => message
            .text(format!(
                "But the missing `{closer}` may belong to another {name}. \
                 The indentation suggests that this one should have ended on line {}:",
                suspect.last_line
            ))
            .excerpt(suspect.opener),
    }
}

fn describe(error: &Error) -> Message {
    let span = error.span;
    match &error.kind {
        ErrorKind::InvalidKeyword(problem) => invalid_keyword(*problem, span),
        ErrorKind::IntegerOutOfRange => Message::new("INTEGER OUT OF RANGE")
            .text("This number is too large for me to represent:")
            .excerpt(span)
            .text(format!(
                "Integers must fit in 64 bits, so they go from {} to {}.",
                i64::MIN,
                i64::MAX
            )),
        ErrorKind::FloatOutOfRange(FloatProblem::TooSmall) => Message::new("FLOAT OUT OF RANGE")
            .text("This number is so close to zero that it would silently become 0.0:")
            .excerpt(span)
            .text("If you meant zero, write `0.0`."),
        ErrorKind::FloatOutOfRange(FloatProblem::TooLarge) => Message::new("FLOAT OUT OF RANGE")
            .text("This number is too large for me to represent as a float:")
            .excerpt(span)
            .text("Floats go up to about 1.8e308."),
        ErrorKind::UnclosedString => Message::new("UNCLOSED STRING")
            .text("I found the start of a string, but I never found the end:")
            .excerpt(span)
            .text(
                "A string must end with a `\"` on the same line. \
                 To put a line break inside a string, write `\\n`.",
            ),
        ErrorKind::InvalidEscape { character } => Message::new("INVALID ESCAPE")
            .text(format!("I do not know the escape `\\{character}`:"))
            .excerpt(span)
            .text(
                "These are the escapes I understand: `\\\"`, `\\\\`, `\\n` and `\\t`. \
                 To write a backslash, use `\\\\`.",
            ),
        ErrorKind::UnclosedCollection {
            collection,
            suspect,
        } => unclosed_collection(*collection, *suspect, span),
        ErrorKind::UnexpectedCloser { character } => Message::new("UNEXPECTED CLOSING BRACKET")
            .text(format!(
                "I found a `{character}` that does not close anything:"
            ))
            .excerpt(span)
            .text(format!(
                "Every closing bracket needs a matching opening bracket before it. \
                 Maybe there is one `{character}` too many?"
            )),
        ErrorKind::MismatchedCloser {
            collection,
            opener,
            found,
        } => {
            let closer = collection.closer();
            Message::new("MISMATCHED BRACKET")
                .text(format!(
                    "I was reading a {} that starts here:",
                    collection.name()
                ))
                .excerpt(*opener)
                .text(format!(
                    "I expected it to end with `{closer}`, but I found `{found}`:"
                ))
                .excerpt(span)
                .text(format!(
                    "A `{}` must be closed by `{closer}`.",
                    collection.opener()
                ))
        }
        ErrorKind::OddMap { count } => Message::new("INCOMPLETE MAP")
            .text(format!(
                "A map needs a value for every key, but this map has {}:",
                plural(*count, "form")
            ))
            .excerpt(span)
            .text(
                "Keys and values come in pairs, like `{:a 1 :b 2}`. \
                 Is a value missing, or is there an extra key?",
            ),
        ErrorKind::UnsupportedSyntax(unsupported) => Message::new("UNSUPPORTED SYNTAX")
            .text(format!(
                "I found a `{}`, which Rasma does not support:",
                unsupported.character()
            ))
            .excerpt(span)
            .text(match unsupported {
                Unsupported::Hash => "Rasma has no sets, tagged literals or `#_` discards.",
                Unsupported::Backslash => "Rasma has no character literals. Use a string instead.",
                Unsupported::Caret => "Rasma has no metadata.",
                Unsupported::Apostrophe => "A string is written in double quotes, like `\"Save\"`.",
            }),
        ErrorKind::NameBeforeBracket { name } => Message::new("NAME BEFORE A BRACKET")
            .text(format!("I found `{name}` right before an opening bracket:"))
            .excerpt(span)
            .text(format!(
                "In Rasma the name goes inside the brackets, like `({name} ...)`. If these are two \
                 separate things, put a space between them."
            )),
        ErrorKind::TooDeep { limit } => Message::new("TOO MANY OPEN BRACKETS")
            .text(format!(
                "I found more than {limit} brackets inside each other:"
            ))
            .excerpt(span)
            .text("Are some closing brackets missing before this one?"),

        ErrorKind::MalformedForm(form) => malformed(form.name(), form.usage(), span),
        ErrorKind::EmptyMenuItem => {
            malformed("item", "(item :label \"Open\" :action \"app.open\")", span)
        }
        ErrorKind::MissingMenuId => Message::new("MISSING MENU ID")
            .text("This menu has no id, so nothing can use it:")
            .excerpt(span)
            .text(
                "Give it one with `:id`, like `(menu :id primary-menu ...)`, or write the \
                 menu where it is used, like `:menu-model (menu ...)`.",
            ),
        ErrorKind::MisplacedForm(form) => Message::new("MISPLACED FORM")
            .text(format!(
                "I found {} `{}` form where it is not allowed:",
                article(form.name()),
                form.name()
            ))
            .excerpt(span)
            .text(format!(
                "The `{}` form can only be used {}",
                form.name(),
                allowed_place(*form)
            )),
        ErrorKind::UnknownForm { name, suggestion } => {
            let message = Message::new("UNKNOWN FORM")
                .text(format!("I do not know a form called `{name}`:"))
                .excerpt(span)
                .did_you_mean(Some(suggestion.to_string()));
            match Form::from_name(suggestion) {
                Some(form) => message.text(format!("It is written like `{}`.", form.usage())),
                None => message,
            }
        }
        ErrorKind::UnexpectedForm { found, place } => {
            let (place, hint) = describe_place(*place);
            Message::new("UNEXPECTED FORM")
                .text(format!("I did not expect {} {place}:", phrase(*found)))
                .excerpt(span)
                .text(hint)
        }
        ErrorKind::EmptyList => invalid_list("I found an empty list:".to_string(), span),
        ErrorKind::InvalidListHead { found } => invalid_list(
            format!("I found a list that starts with {}:", phrase(*found)),
            span,
        ),
        ErrorKind::MissingValue { keyword, expected } => Message::new("MISSING VALUE")
            .text(format!("The keyword `:{keyword}` has no value after it:"))
            .excerpt(span)
            .text(match expected {
                None => "Every keyword needs one value, like `:spacing 12` or `:label \"Hello\"`."
                    .to_string(),
                Some(Expected::Type) => {
                    let example = example_type(keyword);
                    format!("`:{keyword}` needs a type, like `:{keyword} {example}`.")
                }
                Some(Expected::Symbol) => {
                    format!("`:{keyword}` needs a name without quotes, like `:{keyword} my_name`.")
                }
                Some(expected) => {
                    format!("`:{keyword}` needs {}.", expected_phrase(*expected))
                }
            }),
        ErrorKind::KeywordAsValue { keyword, found } => Message::new("MISSING VALUE")
            .text(format!(
                "`:{keyword}` needs a value, but I found another keyword after it, `:{found}`:"
            ))
            .excerpt(span)
            .text(format!(
                "If that is the value, write it without the colon, like `:{keyword} {found}`."
            )),
        ErrorKind::PropertyWithoutColon { name } => Message::new("PROPERTY WITHOUT A COLON")
            .text(format!("I found `{name}` where I expected a property:"))
            .excerpt(span)
            .text(format!(
                "The name of a property starts with a colon, like `:{name}`."
            )),
        ErrorKind::WrongValueType {
            keyword,
            expected,
            found,
        } => {
            let found = match (expected, found) {
                // the only numbers it does not accept
                (Expected::Amount, Found::Integer | Found::Float) => "a negative number",
                _ => phrase(*found),
            };
            let message = Message::new("WRONG KIND OF VALUE")
                .text(format!(
                    "`:{keyword}` needs {}, but I found {}:",
                    expected_phrase(*expected),
                    found
                ))
                .excerpt(span);
            if *expected == Expected::Target {
                message.text(format!(
                    "The value is sent to the action as it is. Text needs quotes, like \
                     `:{keyword} \"light\"`, and cannot be translated."
                ))
            } else {
                message
            }
        }
        ErrorKind::FormAsValue { form, keyword, key } => {
            let form = form.name();
            Message::new("FORM AS A VALUE")
                .text(format!(
                    "I found {} `{form}` form where the value of `:{keyword}` should be:",
                    article(form)
                ))
                .excerpt(span)
                .text(format!(
                    "The `{form}` form is not a value. It stands on its own inside an object. If \
                     that is what you meant, then this property is missing its value:"
                ))
                .excerpt(*key)
        }
        ErrorKind::UnknownOption {
            form,
            option,
            allowed,
            suggestion,
        } => {
            let allowed: Vec<String> = allowed.iter().map(|name| format!("`:{name}`")).collect();
            Message::new("UNKNOWN OPTION")
                .text(format!(
                    "The `{}` form has no option called `:{option}`:",
                    form.name()
                ))
                .excerpt(span)
                .text(format!(
                    "The options it understands are {}.",
                    join_and(&allowed)
                ))
                .did_you_mean(suggestion.map(|name| format!(":{name}")))
        }
        ErrorKind::InvalidTestValue { name, is_ratio } => Message::new("WRONG KIND OF VALUE")
            .text(format!(
                "I cannot use this as the value of `:{name}` in a condition:"
            ))
            .excerpt(span)
            .text(if *is_ratio {
                "It needs the width and the height as whole numbers, like `4/3`, or one whole \
                 number."
            } else {
                "It needs a number with the unit `sp`, `px` or `pt`, like `500sp`. A number \
                 without a unit is in pixels."
            }),
        ErrorKind::UngroupedTests => Message::new("TESTS WITHOUT `and` OR `or`")
            .text("I found a second test in the same `condition` form:")
            .excerpt(span)
            .text(
                "Put them inside `(and ...)` if all of them must hold, or inside `(or ...)` if \
                 one is enough, like `(condition (and :min-width 400sp :max-width 800sp))`.",
            ),
        ErrorKind::ConditionAsProperty => Message::new("CONDITION AS A PROPERTY")
            .text("GTK cannot read the condition of a breakpoint as a property:")
            .excerpt(span)
            .text("Write it as a form instead, like `(condition :max-width 500sp)`."),
        ErrorKind::MultipleConditions { first } => Message::new("MORE THAN ONE CONDITION")
            .text("I found a second condition in this breakpoint. The first one is here:")
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span)
            .text(
                "A breakpoint has one condition. Put several tests inside `(and ...)` or \
                 `(or ...)`.",
            ),
        ErrorKind::UnknownAppearance { name, suggestion } => Message::new("UNKNOWN APPEARANCE")
            .text(format!("A button cannot have the appearance `{name}`:"))
            .excerpt(span)
            .text("It can be `default`, `suggested` or `destructive`.")
            .did_you_mean(suggestion.map(str::to_string)),
        ErrorKind::UnknownPosition { name, suggestion } => Message::new("UNKNOWN POSITION")
            .text(format!("A mark cannot have the position `{name}`:"))
            .excerpt(span)
            .text("It can be `top`, `bottom`, `left` or `right`.")
            .did_you_mean(suggestion.map(str::to_string)),
        ErrorKind::DuplicateResponse { id, first } => Message::new("DUPLICATE RESPONSE")
            .text(format!(
                "Two responses of this dialog are called `{id}`. The first one is here:"
            ))
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span)
            .text("Your application uses the name to know which button was clicked."),
        ErrorKind::DuplicateWidget { id, first } => Message::new("DUPLICATE WIDGET")
            .text(format!(
                "I found `{id}` twice in the same `widgets` form. The first one is here:"
            ))
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span)
            .text("A widget only needs to be listed once, so remove one of them."),
        ErrorKind::NestedWidgets { inner, outer } => Message::new("NESTED WIDGETS")
            .text(format!(
                "`{inner}` is inside `{outer}`, so they cannot be in the same size group:"
            ))
            .excerpt(span)
            .text(
                "The size of a widget depends on what is inside it, so GTK would never finish \
                 measuring them, and crash. Remove one of the two from the group.",
            ),
        ErrorKind::NilValue => Message::new("NIL IS NOT A VALUE")
            .text("I found `nil` where a value is needed:")
            .excerpt(span)
            .text(
                "Leave the property out if it should have no value. To clear a property while \
                 a breakpoint applies, write `(unset button :child)`.",
            ),
        ErrorKind::TranslationInVector => Message::new("TRANSLATION IN A VECTOR")
            .text("I found a translatable string inside a vector:")
            .excerpt(span)
            .text(
                "GTK cannot translate the items of a vector one by one. In a `Gtk.StringList`, \
                 use the `strings` form instead, like `(strings \"Violin\" (_ \"Harp\"))`.",
            ),
        ErrorKind::MapNotSupported => Message::new("MAPS ARE NOT USED YET")
            .text("I found a map, but nothing in Rasma uses maps yet:")
            .excerpt(span),
        ErrorKind::DuplicateUsing { library, first } => Message::new("DUPLICATE USING")
            .text(format!(
                "The library `{library}` is declared twice. The first one is here:"
            ))
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span)
            .text("A library can only be declared once."),
        ErrorKind::ReservedLibrary => Message::new("RESERVED NAME")
            .text("`app` is not a library. It stands for your own application:")
            .excerpt(span)
            .text("You can use your own types, like `app.Song`, without declaring anything."),
        ErrorKind::DuplicateId { id, first } => Message::new("DUPLICATE ID")
            .text(format!(
                "The id `{id}` is used twice. The first one is here:"
            ))
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span)
            .text("Ids must be unique within a file."),
        ErrorKind::NotInt32 { is_target } => Message::new("NUMBER OUT OF RANGE")
            .text(if *is_target {
                "This number does not fit in the target of an action:"
            } else {
                "This number does not fit in an expression:"
            })
            .excerpt(span)
            .text("A whole number here is a 32-bit integer, from -2147483648 to 2147483647."),
        ErrorKind::OptionsOnExpression => Message::new("OPTIONS ON AN EXPRESSION")
            .text("A `bind` form that holds an expression takes no options:")
            .excerpt(span)
            .text(
                "Options like `:bidirectional` only work when you bind directly to a \
                 property, like `(bind template :dark-mode :bidirectional true)`.",
            ),
        ErrorKind::ChainInBinding => Message::new("TOO MANY STEPS")
            .text("This `bind` reads one property, but I found another step after it:")
            .excerpt(span)
            .text(
                "To go further than one property, use a lookup, like \
                 `(bind (lookup template :item :as app.Song :title))`.",
            ),
        ErrorKind::DottedProperty { object, property } => Message::new("PROPERTY AFTER A DOT")
            .text("I found a property written with a dot:")
            .excerpt(span)
            .text(format!(
                "In Rasma a property is a keyword, so write `{object} :{property}`."
            )),
        ErrorKind::MissingReturnType => Message::new("MISSING RETURN TYPE")
            .text("This closure does not say what type it returns:")
            .excerpt(span)
            .text(
                "GTK cannot know what a function of your application returns. Name it with \
                 `:returns`, like `(closure format_size (lookup file :size) :returns string)`.",
            ),
        ErrorKind::InvalidReturnType { name } => Message::new("UNKNOWN RETURN TYPE")
            .text(format!("I do not recognize the type `{name}`:"))
            .excerpt(span)
            .text(
                "A closure returns `string`, `int`, `bool`, `double`, or a class like \
                 `Gtk.StringObject` or `app.Song`.",
            ),
        ErrorKind::TypeWithoutProperty => Message::new("UNUSED TYPE")
            .text("No property is read after this `:as`, so it has no effect:")
            .excerpt(span)
            .text(
                "`:as` comes before the property that needs it, like \
                 `(lookup template :item :as app.Song :title)`.",
            ),
        ErrorKind::ConsecutiveTypes { first } => Message::new("TWO TYPES IN A ROW")
            .text("I found two types for the same step of this lookup. The first one is here:")
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span)
            .text(
                "`:as` says what type the steps before it lead to, so there can only be one \
                 before each property. Please remove one of them.",
            ),
        ErrorKind::UntypedThis => Message::new("MISSING TYPE")
            .text("This lookup starts from `this`, but does not say what type it is:")
            .excerpt(span)
            .text(
                "GTK cannot know the type of `this`. Name it with `:as`, like \
                 `(lookup this :as app.Language :name)`.",
            ),
        ErrorKind::ReservedId { name } => {
            let meaning = if name == THIS_ID {
                "In a lookup, `this` means the object the expression is evaluated for"
            } else {
                "In a binding, `template` means the template being defined"
            };
            Message::new("RESERVED ID")
                .text(format!("`{name}` cannot be used as an id:"))
                .excerpt(span)
                .text(format!(
                    "{meaning}, so no object can be called that. Please pick another id."
                ))
        }
        ErrorKind::DuplicateProperty {
            name,
            first,
            from,
            first_from,
        } => {
            let origin = |form: &Option<Form>| match form {
                Some(form) => format!(" (it comes from a `{}` form)", form.name()),
                None => String::new(),
            };
            Message::new("DUPLICATE PROPERTY")
                .text(format!(
                    "I found `:{name}` twice in the same object. The first one{} is here:",
                    origin(first_from)
                ))
                .excerpt(*first)
                .text(format!("and the second one{} is here:", origin(from)))
                .excerpt(span)
        }
        ErrorKind::UnknownAccessibilityName { name, suggestion } => {
            Message::new("UNKNOWN ACCESSIBILITY NAME")
                .text(format!(
                    "GTK has no accessibility information called `:{name}`:"
                ))
                .excerpt(span)
                .text(
                    "The names are those of `Gtk.AccessibleProperty`, `Gtk.AccessibleRelation` \
                     and `Gtk.AccessibleState`, like `:label`, `:labelled-by` and `:expanded`.",
                )
                .did_you_mean(suggestion.as_ref().map(|name| format!(":{name}")))
        }
        ErrorKind::ListInRelation { name } => Message::new("LIST IN A RELATION")
            .text(format!("I found a list of ids for `:{name}`:"))
            .excerpt(span)
            .text(format!(
                "GTK can only read one id for a relation from a file, like `:{name} title`. \
                 To use more than one, set the relation in the code of your application."
            )),
        ErrorKind::DuplicateExtends { first } => Message::new("DUPLICATE EXTENDS")
            .text(format!(
                "This template already extends `{first}`, but I found another `:extends`:"
            ))
            .excerpt(span)
            .text("A template can only extend one type."),
        ErrorKind::DuplicateOption { form, name, first } => Message::new("DUPLICATE OPTION")
            .text(format!(
                "I found `{name}` twice in the same `{}` form. The first one is here:",
                form.name()
            ))
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span),
        ErrorKind::DuplicateAttribute { name, first, owner } => Message::new("DUPLICATE ATTRIBUTE")
            .text(format!(
                "I found the attribute `:{name}` twice in the same {}. \
                     The first one is here:",
                owner_name(*owner)
            ))
            .excerpt(*first)
            .text("and the second one is here:")
            .excerpt(span),
        ErrorKind::InvalidTagName { name } => Message::new("INVALID TAG NAME")
            .text(format!("I do not recognize `{name}` as a tag name:"))
            .excerpt(span)
            .text(
                "A tag name is the name of the XML element, made of letters, digits, \
                 `-` and `_`, like `(tag condition ...)`.",
            ),
        ErrorKind::MultipleTranslationDomains { first } => {
            Message::new("MORE THAN ONE TRANSLATION DOMAIN")
                .text("I found a second translation domain in this file. The first one is here:")
                .excerpt(*first)
                .text("and the second one is here:")
                .excerpt(span)
                .text("All the translations of a file come from one domain.")
        }
        ErrorKind::MultipleTemplates { first } => Message::new("MORE THAN ONE TEMPLATE")
            .text("I found a second template in this file:")
            .excerpt(span)
            .text("The first one is here:")
            .excerpt(*first)
            .text(
                "GTK loads a template by its type, so a file should hold only one. \
                 Put each template in its own file.",
            ),
        ErrorKind::MultipleItemTemplates { first } => Message::new("MORE THAN ONE TEMPLATE")
            .text("I found a second template in this factory:")
            .excerpt(span)
            .text("The first one is here:")
            .excerpt(*first)
            .text("A factory makes every item from the same template, so it can hold only one."),
        ErrorKind::InvalidItemTemplate { name } => Message::new("NOT A LIST ITEM")
            .text(format!(
                "A factory cannot make list items of the type `{name}`:"
            ))
            .excerpt(span)
            .text(
                "Use `Gtk.ListItem` for the rows of a list, `Gtk.ListHeader` for the headers \
                 of its sections, or `Gtk.ColumnViewCell` and `Gtk.ColumnViewRow` for the \
                 cells and rows of a column view.",
            ),
        ErrorKind::ChildOfItemTemplate { has_child } => Message::new("CHILD IN A LIST ITEM")
            .text("A list item is not a widget, so nothing can be nested directly in it:")
            .excerpt(span)
            .text(if *has_child {
                "Write it as the value of `:child`, like `:child (Gtk.Label ...)`."
            } else {
                "A `Gtk.ColumnViewRow` only has properties. What it shows comes from the \
                 factories of the columns."
            }),
        ErrorKind::InvalidTypeName {
            name,
            suggestions,
            guess,
        } => {
            // the last part of a name like `Gtk/Box` or `a.b.Song`
            let own = name.rsplit(['/', '.', ':']).next().unwrap_or(name);
            let message = Message::new("UNKNOWN TYPE NAME")
                .text(format!("I do not recognize the type name `{name}`:"))
                .excerpt(span);
            if let (true, Some(guess)) = (suggestions.is_empty(), guess) {
                let guess = match guess {
                    Guess::Signal => {
                        format!("If `{name}` is a signal, write `(on {name} my_callback)`.")
                    }
                    Guess::Relation => format!(
                        "If `{name}` is the place where a child goes, it needs a colon, like \
                         `(:{name} ...)`."
                    ),
                };
                return message
                    .text(guess)
                    .text("The name of a type looks like `Gtk.Box`, or like `app.Song`.");
            }
            if suggestions.is_empty() {
                return message.text(format!(
                    "A type from a library is written `Namespace.Class`, like `Gtk.Box`. \
                     Your own widget is written `app.Name`, like `app.{own}`."
                ));
            }
            let types: Vec<String> = suggestions.iter().map(|t| format!("`{t}`")).collect();
            message
                .text(format!("Did you mean {}?", join(&types, "or")))
                .text(format!(
                    "A type from a library starts with the name of the library. Your own \
                     widget is written `app.Name`, like `app.{own}`."
                ))
        }
        ErrorKind::InvalidTemplateName { name } => Message::new("INVALID TEMPLATE NAME")
            .text(format!("I do not recognize the template name `{name}`:"))
            .excerpt(span)
            .text(
                "A template for your own widget is named plainly, like \
                 `(template MyWindow ...)`. A template for a library type uses its full \
                 name, like `(template Gtk.ListItem ...)`.",
            ),
        ErrorKind::MissingUsing { library } => Message::new("MISSING USING FORM")
            .text(format!(
                "This file uses {library}, but it never says which version:"
            ))
            .excerpt(span)
            .text(match library.as_str() {
                "Gtk" => "Add `(using Gtk 4.0)` near the top of the file.".to_string(),
                "Adw" => "Add `(using Adw 1)` near the top of the file.".to_string(),
                _ => format!(
                    "Add `(using {library} VERSION)` near the top of the file, with the \
                     version you want to use."
                ),
            }),
        ErrorKind::MisspeltLibrary { library, declared } => Message::new("UNKNOWN LIBRARY")
            .text(format!(
                "This file does not declare a library called `{library}`:"
            ))
            .excerpt(span)
            .text("Capital letters matter in the names of libraries.")
            .did_you_mean(Some(declared.clone())),
        ErrorKind::UnsupportedGtkVersion { version } => Message::new("UNSUPPORTED GTK VERSION")
            .text(format!(
                "This file declares GTK {version}, but Rasma only supports GTK 4.0:"
            ))
            .excerpt(span)
            .text(
                "Write `(using Gtk 4.0)` instead. This is the version of the GTK 4 API, \
                 so it stays 4.0 whichever GTK 4 release you have installed.",
            ),
        ErrorKind::UnknownId { name, .. } if name == TEMPLATE_ID => {
            Message::new("NO TEMPLATE HERE")
                .text("I found `template`, but this file has no template:")
                .excerpt(span)
                .text(
                    "`template` refers to the template being defined, so it can only be \
                     used inside a `(template ...)`.",
                )
        }
        ErrorKind::UnknownId { name, .. } if name == THIS_ID => Message::new("MISPLACED `this`")
            .text("I found `this` where an id is needed:")
            .excerpt(span)
            .text(
                "`this` can only be the start of a lookup, like \
                 `(lookup this :as app.Language :name)`.",
            ),
        ErrorKind::UnknownId { name, suggestion } => Message::new("UNKNOWN ID")
            .text(format!(
                "I cannot find an object or a menu with the id `{name}`:"
            ))
            .excerpt(span)
            .text(format!(
                "Objects and menus get an id with `:id`, like `:id {name}`."
            ))
            .did_you_mean(suggestion.clone()),
        ErrorKind::UnknownType {
            library,
            name,
            suggestion,
        } => {
            let message = Message::new("UNKNOWN TYPE")
                .text(format!("{library} has no type called `{name}`:"))
                .excerpt(span);
            suggestion_or_version(message, suggestion.clone(), name)
        }
        ErrorKind::UnknownProperty {
            type_name,
            property,
            usage,
            suggestion,
            signal,
        } => {
            let origin = match usage {
                Usage::Shorthand(form) => format!(", which the `{}` form sets", form.name()),
                Usage::Plain | Usage::Lookup => String::new(),
            };
            let message = Message::new("UNKNOWN PROPERTY")
                .text(format!(
                    "`{type_name}` has no property called `:{property}`{origin}:"
                ))
                .excerpt(span);
            let form = Form::from_name(property).filter(|form| form.is_part_of_object());
            if let (Usage::Plain, Some(form)) = (usage, form) {
                message.text(format!(
                    "`{property}` is a form, and not a property. It is written like `{}`.",
                    form.usage()
                ))
            } else if let (Usage::Plain, Some(signal)) = (usage, signal) {
                message.text(format!(
                    "`{signal}` is a signal. Connect it with `(on {signal} my_callback)`."
                ))
            } else if *usage == Usage::Lookup && suggestion.is_none() {
                message.text(format!(
                    "If you know that this step leads to a more specific type, name it with \
                     `:as`, like `:as app.Song :{property}`."
                ))
            } else if *usage == Usage::Shorthand(Form::Margins) {
                message.text("Only widgets have margins.")
            } else {
                let suggestion = suggestion.as_ref().map(|name| format!(":{name}"));
                suggestion_or_version(message, suggestion, type_name)
            }
        }
        ErrorKind::ReadOnlyProperty { property } => Message::new("READ-ONLY PROPERTY")
            .text(format!("`:{property}` cannot be set:"))
            .excerpt(span)
            .text("Only GTK can change it. You can read it, in a `bind` or a `lookup`."),
        ErrorKind::UnknownSignal {
            type_name,
            signal,
            suggestion,
        } => {
            let message = Message::new("UNKNOWN SIGNAL")
                .text(format!("`{type_name}` has no signal called `{signal}`:"))
                .excerpt(span);
            suggestion_or_version(message, suggestion.clone(), type_name)
        }
        ErrorKind::SignalDetail { signal } => Message::new("SIGNAL WITH A DETAIL")
            .text(format!("The signal `{signal}` has nothing after a `::`:"))
            .excerpt(span)
            .text(format!(
                "Only a few signals do, like `notify::title`. Write `{signal}` on its own."
            )),
        ErrorKind::NotAWidget { form, type_name } => Message::new("NOT A WIDGET")
            .text(format!(
                "I found {} `{}` form in {}, which is not a widget:",
                article(form.name()),
                form.name(),
                type_phrase(type_name)
            ))
            .excerpt(span)
            .text("GTK only allows this form in a widget."),
        ErrorKind::UnknownChoice {
            type_name,
            name,
            is_flags,
            known,
            suggestion,
        } => {
            let message = Message::new("UNKNOWN VALUE")
                .text(format!("`{type_name}` has no value called `{name}`:"))
                .excerpt(span)
                .text(format!("It can be {}.", choices(known)))
                .did_you_mean(suggestion.clone());
            // each side of a `|` is checked on its own
            if *is_flags {
                message.text("Several of them are written with a `|` and no spaces, like `a|b`.")
            } else {
                message
            }
        }
        ErrorKind::WrongPropertyValue {
            property,
            key,
            expected,
            found,
        } => {
            let message = Message::new("WRONG KIND OF VALUE")
                .text(format!(
                    "`:{property}` needs {}, but I found {}:",
                    property_phrase(expected),
                    value_phrase(found)
                ))
                .excerpt(span);
            match found {
                FoundValue::String(text) if needs_no_quotes(text, expected) => message.text(
                    format!("Write it without quotes, like `:{property} {text}`."),
                ),
                FoundValue::Object(name) => message
                    .text(format!(
                        "If this `{name}` is a child, and not meant to be the value, then this \
                         property is missing its value:"
                    ))
                    .excerpt(*key),
                _ => message,
            }
        }
    }
}

/// What to say about a name that the type `type_name` or its library does not
/// have.
fn suggestion_or_version(message: Message, suggestion: Option<String>, type_name: &str) -> Message {
    if suggestion.is_some() {
        return message.did_you_mean(suggestion);
    }
    let library = type_name.split('.').next().unwrap_or(type_name);
    message.text(format!(
        "If it is new, the version of {library} that is installed here may be too old."
    ))
}

/// Whether `text` would be the right kind of value without its quotes.
fn needs_no_quotes(text: &str, expected: &PropertyType) -> bool {
    match expected {
        PropertyType::Boolean => matches!(text, "true" | "false"),
        PropertyType::Integer | PropertyType::IntegerOrCharacter => text.parse::<i64>().is_ok(),
        // `parse` also accepts words, like `inf`
        PropertyType::Number => {
            text.parse::<f64>().is_ok() && !text.contains(|c: char| c.is_alphabetic())
        }
        _ => false,
    }
}

fn describe_warning(warning: &Warning, source: &str) -> Message {
    let span = warning.span;
    match &warning.kind {
        WarningKind::UntranslatedText => Message::new("WARNING: TEXT WITHOUT A TRANSLATION")
            .text("People will read this text, but it cannot be translated:")
            .excerpt(span)
            .text(format!("Write it as `(_ {})`.", span.text(source))),
        WarningKind::UnusedLibrary { library } => Message::new("WARNING: UNUSED LIBRARY")
            .text(format!("Nothing in this file is from {library}:"))
            .excerpt(span)
            .text("You can remove this line."),
    }
}

/// Why the GIR files of the libraries could not be used.
pub fn render_load_error(error: &LoadError) -> String {
    let reason = match error {
        LoadError::NotFound { file } => format!(
            "I could not find {file}, which says what the types of the library have. It comes \
             with the development package of the library, which has a name like \
             `gtk4-devel` or `libgtk-4-dev`. If it is installed, check the version in the \
             `using` form. If the file is in an unusual place, name its folder in `GI_GIR_PATH`."
        ),
        LoadError::VersionConflict {
            library,
            versions: [first, second],
        } => format!(
            "This file needs two versions of {library}, {first} and {second}. Another library \
             that it uses may need a version other than the one in the `using` form."
        ),
        LoadError::Unreadable { path, error } => {
            format!("Could not read {}: {error}", path.display())
        }
        LoadError::Invalid { path, error } => {
            format!("{} is not a valid GIR file: {error}", path.display())
        }
    };
    let reason = wrap(&reason);
    format!("{reason}\n\nUse --no-gir to compile without checking types and properties.")
}

fn invalid_keyword(problem: KeywordProblem, span: Span) -> Message {
    let message = Message::new("INVALID KEYWORD");
    match problem {
        KeywordProblem::Empty => message
            .text("I found a colon with no name after it:")
            .excerpt(span)
            .text("A keyword is a colon followed by a name, like `:title`."),
        KeywordProblem::DoubleColon => message
            .text("I found a keyword that starts with two colons:")
            .excerpt(span)
            .text("A keyword has a single colon, like `:title`."),
        KeywordProblem::BadStart(character) => message
            .text(format!(
                "A keyword name must start with a letter, but this one starts with `{character}`:"
            ))
            .excerpt(span)
            .text(
                "Keyword names start with a letter and continue with letters, digits, \
                 `-` and `_`.",
            ),
        KeywordProblem::BadCharacter(character) => {
            let message = message
                .text(format!(
                    "I found a character that is not allowed in a keyword: `{character}`"
                ))
                .excerpt(span)
                .text("Keyword names can only contain letters, digits, `-` and `_`.");
            if character == '.' {
                message.text("Dots are for type names like `Gtk.Label`, not for keyword names.")
            } else {
                message
            }
        }
    }
}

fn malformed(name: &str, usage: &str, span: Span) -> Message {
    Message::new(format!("MALFORMED {} FORM", name.to_uppercase()))
        .text(format!("I could not make sense of this `{name}` form:"))
        .excerpt(span)
        .text(format!("It should look like this: `{usage}`"))
}

fn invalid_list(first: String, span: Span) -> Message {
    Message::new("INVALID LIST").text(first).excerpt(span).text(
        "A list has to start with a type name like `Gtk.Label`, a relation like \
             `:top`, or a form like `on`.",
    )
}

/// "a" or "an", whichever goes before `name`. `using` starts with the sound of
/// a "y".
fn article(name: &str) -> &'static str {
    if name.starts_with(['a', 'e', 'i', 'o', 'u']) && name != Form::Using.name() {
        "an"
    } else {
        "a"
    }
}

fn allowed_place(form: Form) -> &'static str {
    match form {
        Form::Using | Form::TranslationDomain => "at the top level of a file.",
        Form::Menu => "at the top level of a file, or as the value of a property.",
        Form::On
        | Form::Tag
        | Form::Margins
        | Form::Layout
        | Form::Accessibility
        | Form::Styles => "directly inside an object or a template.",
        Form::Widgets => "directly inside a `Gtk.SizeGroup`.",
        Form::Strings => "directly inside a `Gtk.StringList`.",
        Form::Offsets => "directly inside a `Gtk.LevelBar`.",
        Form::Mark => "directly inside a `Gtk.Scale`.",
        Form::Response => "directly inside an `Adw.AlertDialog` or an `Adw.MessageDialog`.",
        Form::Set | Form::Unset | Form::Condition => "directly inside an `Adw.Breakpoint`.",
        Form::And | Form::Or => {
            "inside a `condition` form, like `(condition (and :min-width 400sp :max-width 800sp))`."
        }
        Form::Translate => {
            "where there is text for people, like `:label (_ \"Hello\")` or `(strings (_ \"Harp\"))`."
        }
        Form::Bind => "as the value of a property.",
        Form::Lookup => {
            "inside a `bind` form, like `(bind (lookup ...))`, or as the value of an \
             `:expression` property."
        }
        Form::Try => {
            "inside a `bind` form, like `(bind (try (lookup ...) \"Nobody\"))`, or as the \
             value of an `:expression` property."
        }
        Form::Closure => {
            "inside a `bind` form, like `(bind (closure ...))`, or as the value of an \
             `:expression` property."
        }
        Form::Template => {
            "at the top level of a file, or directly inside a `Gtk.BuilderListItemFactory`."
        }
    }
}

fn phrase(found: Found) -> &'static str {
    match found {
        Found::String => "a string",
        Found::Integer => "an integer",
        Found::Float => "a float",
        Found::Boolean => "a boolean",
        Found::Nil => "nil",
        Found::Symbol => "a symbol",
        Found::Keyword => "a keyword",
        Found::List => "a list",
        Found::Vector => "a vector",
        Found::Map => "a map",
        Found::Relation => "a relation",
    }
}

/// "a `Gtk.Box`" or "an `Adw.Bin`".
fn type_phrase(name: &str) -> String {
    format!("{} `{name}`", article(&name.to_lowercase()))
}

/// The names of the values of an enum, unless there are too many to read.
fn choices(known: &[String]) -> String {
    const MOST: usize = 12;
    let names = known.iter().take(MOST).map(|name| format!("`{name}`"));
    let mut names: Vec<String> = names.collect();
    if known.len() > MOST {
        names.push(plural(known.len() - MOST, "other"));
        return join_and(&names);
    }
    join(&names, "or")
}

fn property_phrase(expected: &PropertyType) -> String {
    match expected {
        PropertyType::Boolean => "`true` or `false`".to_string(),
        PropertyType::Integer | PropertyType::IntegerOrCharacter => "a whole number".to_string(),
        PropertyType::Number => "a number".to_string(),
        PropertyType::Text => "text".to_string(),
        PropertyType::Object(name) => type_phrase(name),
        PropertyType::Choice { type_name, known } => {
            format!("a value of `{type_name}`, which can be {}", choices(known))
        }
        PropertyType::Other(name) => format!("a value of the type `{name}`"),
    }
}

fn value_phrase(found: &FoundValue) -> String {
    match found {
        FoundValue::String(_) => phrase(Found::String).to_string(),
        FoundValue::Integer => phrase(Found::Integer).to_string(),
        FoundValue::Float => phrase(Found::Float).to_string(),
        FoundValue::Boolean => phrase(Found::Boolean).to_string(),
        FoundValue::Vector => phrase(Found::Vector).to_string(),
        FoundValue::Symbol(name) => format!("the symbol `{name}`"),
        FoundValue::Translatable => "a translatable string".to_string(),
        FoundValue::Object(name) => type_phrase(name),
        FoundValue::Reference { id, type_name } => {
            format!("`{id}`, which is {}", type_phrase(type_name))
        }
        FoundValue::Menu => "a menu".to_string(),
    }
}

/// A type that makes sense after `keyword`.
fn example_type(keyword: &str) -> &'static str {
    match keyword {
        "extends" => "Gtk.Box",
        "returns" => "string",
        _ => "app.Song",
    }
}

fn expected_phrase(expected: Expected) -> &'static str {
    match expected {
        Expected::Symbol => "a name without quotes",
        Expected::Type => "a type",
        Expected::String => "a string",
        Expected::Boolean => "`true` or `false`",
        Expected::Integer => "an integer",
        Expected::Amount => "a number that is 0 or higher",
        Expected::Target => "a string, a number, `true` or `false`",
        Expected::Scalar => "a string, a number, `true`, `false` or a symbol",
        Expected::Text => "a string, a number, `true`, `false`, a symbol or `(_ \"text\")`",
    }
}

/// What a duplicate attribute is in.
fn owner_name(owner: AttributeOwner) -> String {
    match owner {
        AttributeOwner::Tag => "tag".to_string(),
        AttributeOwner::MenuItem => "menu item".to_string(),
        AttributeOwner::Section => "section".to_string(),
        AttributeOwner::Submenu => "submenu".to_string(),
        AttributeOwner::Form(form) => format!("`{}` form", form.name()),
    }
}

/// A phrase for the place, and what is expected there.
fn describe_place(place: Place) -> (String, String) {
    let (place, hint) = match place {
        Place::Options(form) => {
            let example = match form {
                Form::On => "(on clicked save_file :after true)",
                Form::Bind => "(bind template :property :inverted true)",
                _ => form.usage(),
            };
            return (
                format!(
                    "among the options of {} `{}` form",
                    article(form.name()),
                    form.name()
                ),
                format!("Options are keyword/value pairs, like `{}`.", example),
            );
        }
        Place::TopLevel => (
            "at the top level of a file",
            "Here I expect declarations like `(using Gtk 4.0)`, a `(template ...)`, or \
             objects like `(Gtk.Window ...)`.",
        ),
        Place::Object => (
            "inside an object",
            "Inside an object I expect properties like `:spacing 12`, child objects like \
             `(Gtk.Label ...)`, relations like `(:top ...)`, and forms like `(on ...)`.",
        ),
        Place::Relation => (
            "inside a relation",
            "A relation like `(:top ...)` holds child objects such as `(Adw.HeaderBar)`.",
        ),
        Place::Value => (
            "as a value",
            "A value can be a string, a number, `true`, `false`, a symbol, a vector, \
             an object like `(Gtk.Label ...)`, `(menu ...)`, `(_ \"text\")` or \
             `(bind template :property)`.",
        ),
        Place::Vector => (
            "inside a vector",
            "A vector only holds plain values: strings, numbers, `true`, `false` and symbols, \
             like `[\"title-1\" \"dim-label\"]`.",
        ),
        Place::Lookup => (
            "inside a `lookup` form",
            "After its start, a `lookup` takes properties like `:title`, and `:as` with a \
             type, like `(lookup template :item :as app.Song :title)`.",
        ),
        Place::Try => (
            "inside a `try` form",
            "A `try` form takes two or more values and uses the first one it can get. Each is \
             an expression like `(lookup song :title)`, or a fixed value: a string, a number, \
             `true`, `false` or `(_ \"text\")`.",
        ),
        Place::Closure => (
            "inside a `closure` form",
            "The arguments of a `closure` are expressions like `(lookup file :size)`, and \
             fixed values: a string, a number, `true`, `false` or `(_ \"text\")`.",
        ),
        Place::Widgets => (
            "inside a `widgets` form",
            "A `widgets` form takes the ids of widgets, like \
             `(widgets button1 button2)`.",
        ),
        Place::Strings => (
            "inside a `strings` form",
            "A `strings` form takes strings, which can be translatable, like \
             `(strings \"Violin\" \"Guitar\" (_ \"Harp\"))`.",
        ),
        Place::Styles => (
            "inside a `styles` form",
            "A `styles` form takes the names of CSS classes as strings, like \
             `(styles \"suggested-action\" \"pill\")`.",
        ),
        Place::Unset => (
            "inside an `unset` form",
            "An `unset` form takes the id of an object and the names of its properties, \
             without values, like `(unset button :child)`.",
        ),
        Place::Condition => (
            "inside a condition",
            "A condition is a test like `:max-width 500sp`, or several of them inside \
             `(and ...)` or `(or ...)`.",
        ),
        Place::Menu => (
            "inside a `menu` form",
            "A menu can have an id, like `:id primary-menu`. It holds items like \
             `(item :label \"Open\" :action \"app.open\")`, sections like `(section ...)` and \
             submenus like `(submenu ...)`.",
        ),
        Place::MenuItem => (
            "inside an `item` form",
            "An item only has attributes: keywords followed by values, like \
             `(item :label \"Open\" :action \"app.open\")`.",
        ),
        Place::Tag => (
            "inside a `tag` form",
            "A `tag` holds attributes like `:object breakpoint_bin`, and content such as a \
             string, a number, a symbol, `(_ \"text\")` or another `(tag ...)`.",
        ),
    };
    (place.to_string(), hint.to_string())
}

/// "a", "a and b" or "a, b and c".
fn join_and(items: &[String]) -> String {
    join(items, "and")
}

/// Joins `items` as a list in prose, with `word` before the last one.
fn join(items: &[String], word: &str) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} {word} {last}", first.join(", ")),
    }
}

#[cfg(test)]
mod tests;
