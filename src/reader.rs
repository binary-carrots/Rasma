//! Turns source text into a tree of nodes.

use crate::ast::{Node, NodeKind, Position, Span};
use crate::error::{Error, ErrorKind, FloatProblem, KeywordProblem, Suspect};
use crate::syntax::{Collection, Unsupported};

/// Reads every top-level form in `source`, stopping at the first error.
pub fn read_all(source: &str) -> Result<Vec<Node>, Error> {
    let mut reader = Reader::new(source);
    let mut forms = Vec::new();
    reader.skip_whitespace();
    while let Some(character) = reader.current() {
        forms.push(reader.read_form(character)?);
        // This form is complete, so nothing in it can be missing a closer.
        reader.suspects.clear();
        reader.skip_whitespace();
    }
    Ok(forms)
}

/// How many brackets can be open at once. No interface needs this many, and
/// without a limit the program would run out of memory for them, and crash.
const MAX_DEPTH: usize = 128;

struct Reader<'a> {
    source: &'a str,
    position: Position,
    /// How many brackets are open.
    depth: usize,
    /// The collections in the current top-level form that the indentation
    /// says should have ended earlier. They only matter if a closer turns out
    /// to be missing.
    suspects: Vec<Suspect>,
}

/// Commas are whitespace, as in Clojure. No-break spaces are not whitespace.
fn is_whitespace(character: char) -> bool {
    match character {
        ',' | '\u{1C}'..='\u{1F}' => true,
        '\u{85}' | '\u{A0}' | '\u{2007}' | '\u{202F}' => false,
        _ => character.is_whitespace(),
    }
}

fn is_line_end(character: char) -> bool {
    matches!(character, '\n' | '\r')
}

fn is_delimiter(character: char) -> bool {
    is_whitespace(character)
        || matches!(character, '"' | ';')
        || Collection::from_opener(character).is_some()
        || Collection::from_closer(character).is_some()
}

impl<'a> Reader<'a> {
    fn new(source: &'a str) -> Reader<'a> {
        Reader {
            source,
            position: Position::START,
            depth: 0,
            suspects: Vec::new(),
        }
    }

    fn rest(&self) -> &'a str {
        &self.source[self.position.offset..]
    }

    fn current(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Moves one character forward, or nowhere at the end of the source. A
    /// line break is `\n`, `\r\n` or a lone `\r`. The pair counts once, at
    /// its `\n`.
    fn advance(&mut self) {
        let mut characters = self.rest().chars();
        let Some(character) = characters.next() else {
            return;
        };
        let is_break = character == '\n' || (character == '\r' && characters.next() != Some('\n'));
        self.position.offset += character.len_utf8();
        if is_break {
            self.position.line += 1;
            self.position.column = 1;
        } else {
            self.position.column += 1;
        }
    }

    fn advance_while(&mut self, condition: impl Fn(char) -> bool) {
        while self.current().is_some_and(&condition) {
            self.advance();
        }
    }

    fn span_from(&self, start: Position) -> Span {
        Span {
            start,
            end: self.position,
        }
    }

    /// Skips whitespace and comments.
    fn skip_whitespace(&mut self) {
        loop {
            self.advance_while(is_whitespace);
            if self.current() != Some(';') {
                return;
            }
            self.advance_while(|character| !is_line_end(character));
        }
    }

    /// Reads the form that starts with `character`, the current character. It
    /// must not be whitespace or the start of a comment.
    fn read_form(&mut self, character: char) -> Result<Node, Error> {
        if character == '"' {
            return self.read_string();
        }
        if let Some(collection) = Collection::from_opener(character) {
            if self.depth == MAX_DEPTH {
                return Err(self.error_here(ErrorKind::TooDeep { limit: MAX_DEPTH }));
            }
            self.depth += 1;
            let node = self.read_collection(collection);
            self.depth -= 1;
            return node;
        }
        if Collection::from_closer(character).is_some() {
            return Err(self.error_here(ErrorKind::UnexpectedCloser { character }));
        }
        if let Some(unsupported) = Unsupported::from_start(character) {
            return Err(self.error_here(ErrorKind::UnsupportedSyntax(unsupported)));
        }
        self.read_atom()
    }

    /// An error about the current character.
    fn error_here(&mut self, kind: ErrorKind) -> Error {
        let start = self.position;
        self.advance();
        Error {
            kind,
            span: self.span_from(start),
        }
    }

    fn read_atom(&mut self) -> Result<Node, Error> {
        let start = self.position;
        self.advance_while(|character| !is_delimiter(character));
        let span = self.span_from(start);
        match classify_token(span.text(self.source)) {
            Ok(NodeKind::Symbol(name)) if self.current() == Some('(') => Err(Error {
                kind: ErrorKind::NameBeforeBracket { name },
                span,
            }),
            Ok(kind) => Ok(Node { kind, span }),
            Err(kind) => Err(Error { kind, span }),
        }
    }

    /// Reads a string. The current character must be the opening quote.
    fn read_string(&mut self) -> Result<Node, Error> {
        let start = self.position;
        let mut text = String::new();
        self.advance();
        loop {
            let character = self.current_in_string(start)?;
            let character_start = self.position;
            self.advance();
            match character {
                '"' => {
                    return Ok(Node {
                        kind: NodeKind::String(text),
                        span: self.span_from(start),
                    });
                }
                '\\' => {
                    let escaped = self.current_in_string(start)?;
                    self.advance();
                    text.push(match escaped {
                        '"' => '"',
                        '\\' => '\\',
                        'n' => '\n',
                        't' => '\t',
                        character => {
                            return Err(Error {
                                kind: ErrorKind::InvalidEscape { character },
                                span: self.span_from(character_start),
                            });
                        }
                    });
                }
                _ => text.push(character),
            }
        }
    }

    /// The current character of the string that began at `start`. A string
    /// must be closed on the line it starts on.
    fn current_in_string(&self, start: Position) -> Result<char, Error> {
        self.current()
            .filter(|character| !is_line_end(*character))
            .ok_or(Error {
                kind: ErrorKind::UnclosedString,
                span: self.span_from(start),
            })
    }

    /// The column of the first thing on the line that `position` is on.
    fn indentation(&self, position: Position) -> usize {
        let before = &self.source[..position.offset];
        let line = before.rsplit(is_line_end).next().unwrap_or_default();
        1 + line.chars().take_while(|c| is_whitespace(*c)).count()
    }

    /// Reads a list, vector or map. The current character must be its opener.
    fn read_collection(&mut self, collection: Collection) -> Result<Node, Error> {
        let start = self.position;
        self.advance();
        let opener = self.span_from(start);
        let mut children: Vec<Node> = Vec::new();
        loop {
            self.skip_whitespace();
            match self.current() {
                // Point at the opener: the end of the file says nothing.
                None => {
                    return Err(Error {
                        kind: ErrorKind::UnclosedCollection {
                            collection,
                            suspect: self
                                .suspects
                                .iter()
                                .find(|suspect| suspect.collection == collection)
                                .copied(),
                        },
                        span: opener,
                    });
                }
                Some(character) if character == collection.closer() => {
                    self.advance();
                    break;
                }
                Some(found) if Collection::from_closer(found).is_some() => {
                    return Err(self.error_here(ErrorKind::MismatchedCloser {
                        collection,
                        opener,
                        found,
                    }));
                }
                Some(character) => {
                    let last_line = children.last().map_or(start.line, |c| c.span.end.line);
                    // A child on a new line should be indented further than
                    // the line its parent starts on.
                    if self.position.line > last_line
                        && self.position.column <= self.indentation(start)
                    {
                        self.suspects.push(Suspect {
                            collection,
                            opener,
                            last_line,
                        });
                    }
                    children.push(self.read_form(character)?);
                }
            }
        }

        let span = self.span_from(start);
        let kind = match collection {
            Collection::List => NodeKind::List(children),
            Collection::Vector => NodeKind::Vector(children),
            Collection::Map => {
                NodeKind::Map(pair_up(children).map_err(|kind| Error { kind, span })?)
            }
        };
        Ok(Node { kind, span })
    }
}

fn pair_up(children: Vec<Node>) -> Result<Vec<(Node, Node)>, ErrorKind> {
    let count = children.len();
    let mut entries = Vec::with_capacity(count / 2);
    let mut children = children.into_iter();
    while let Some(key) = children.next() {
        let value = children.next().ok_or(ErrorKind::OddMap { count })?;
        entries.push((key, value));
    }
    Ok(entries)
}

fn classify_token(token: &str) -> Result<NodeKind, ErrorKind> {
    if let Some(name) = token.strip_prefix(':') {
        return match keyword_problem(name) {
            Some(problem) => Err(ErrorKind::InvalidKeyword(problem)),
            None => Ok(NodeKind::Keyword(name.to_string())),
        };
    }
    match token {
        "true" => Ok(NodeKind::Boolean(true)),
        "false" => Ok(NodeKind::Boolean(false)),
        "nil" => Ok(NodeKind::Nil),
        _ if is_integer(token) => token
            .parse()
            .map(NodeKind::Integer)
            .map_err(|_| ErrorKind::IntegerOutOfRange),
        _ if is_float(token) => parse_float(token),
        _ => Ok(NodeKind::Symbol(token.to_string())),
    }
}

fn keyword_problem(name: &str) -> Option<KeywordProblem> {
    match name.chars().next() {
        None => Some(KeywordProblem::Empty),
        Some(':') => Some(KeywordProblem::DoubleColon),
        Some(first) if !first.is_ascii_alphabetic() => Some(KeywordProblem::BadStart(first)),
        Some(_) => name
            .chars()
            .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
            .map(KeywordProblem::BadCharacter),
    }
}

fn without_sign(token: &str) -> &str {
    token.strip_prefix(['+', '-']).unwrap_or(token)
}

fn all_digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_integer(token: &str) -> bool {
    let digits = without_sign(token);
    !digits.is_empty() && all_digits(digits)
}

/// Digits with a dot, an exponent or both: `4.0`, `.5`, `4.`, `1e5`.
fn is_float(token: &str) -> bool {
    let unsigned = without_sign(token);
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let mantissa_is_valid = match mantissa.split_once('.') {
        Some((whole, fraction)) => {
            all_digits(whole) && all_digits(fraction) && !(whole.is_empty() && fraction.is_empty())
        }
        None => exponent.is_some() && is_integer(mantissa) && all_digits(mantissa),
    };
    mantissa_is_valid && exponent.is_none_or(is_integer)
}

fn parse_float(token: &str) -> Result<NodeKind, ErrorKind> {
    let value: f64 = token
        .parse()
        .expect("is_float accepts only what f64 can parse");
    let mantissa = token.split(['e', 'E']).next().unwrap_or_default();
    if value.is_infinite() {
        Err(ErrorKind::FloatOutOfRange(FloatProblem::TooLarge))
    } else if value == 0.0 && mantissa.contains(|c| matches!(c, '1'..='9')) {
        Err(ErrorKind::FloatOutOfRange(FloatProblem::TooSmall))
    } else {
        Ok(NodeKind::Float(value))
    }
}

#[cfg(test)]
mod tests;
