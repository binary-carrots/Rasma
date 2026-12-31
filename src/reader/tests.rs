use super::*;
use crate::ast::format_tree;

fn read(source: &str) -> Vec<Node> {
    read_all(source).unwrap_or_else(|error| panic!("{source:?}: {error:?}"))
}

fn read_one(source: &str) -> Node {
    let mut forms = read(source);
    assert_eq!(forms.len(), 1, "{source:?}");
    forms.remove(0)
}

fn kind(source: &str) -> NodeKind {
    read_one(source).kind
}

fn error(source: &str) -> Error {
    match read_all(source) {
        Ok(forms) => panic!("{source:?} has no error: {forms:?}"),
        Err(error) => error,
    }
}

/// Start line, start column, end line and end column.
fn location(span: Span) -> [usize; 4] {
    [
        span.start.line,
        span.start.column,
        span.end.line,
        span.end.column,
    ]
}

fn offsets(span: Span) -> [usize; 2] {
    [span.start.offset, span.end.offset]
}

/// The tree without spans, written the way it would be in a file.
fn show(node: &Node) -> String {
    let join = |nodes: &[Node]| nodes.iter().map(show).collect::<Vec<_>>().join(" ");
    match &node.kind {
        NodeKind::String(text) => format!("{text:?}"),
        NodeKind::Integer(value) => value.to_string(),
        NodeKind::Float(value) => format!("{value:?}"),
        NodeKind::Boolean(value) => value.to_string(),
        NodeKind::Nil => "nil".to_string(),
        NodeKind::Symbol(name) => name.clone(),
        NodeKind::Keyword(name) => format!(":{name}"),
        NodeKind::List(items) => format!("({})", join(items)),
        NodeKind::Vector(items) => format!("[{}]", join(items)),
        NodeKind::Map(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(key, value)| format!("{} {}", show(key), show(value)))
                .collect();
            format!("{{{}}}", entries.join(", "))
        }
    }
}

fn show_all(source: &str) -> Vec<String> {
    read(source).iter().map(show).collect()
}

fn symbol(name: &str) -> NodeKind {
    NodeKind::Symbol(name.to_string())
}

fn keyword(name: &str) -> NodeKind {
    NodeKind::Keyword(name.to_string())
}

fn string(text: &str) -> NodeKind {
    NodeKind::String(text.to_string())
}

// --- Moving through the source ---------------------------------------------

#[test]
fn advancing_counts_lines_and_columns() {
    let mut reader = Reader::new("A\nB");
    assert_eq!(reader.current(), Some('A'));
    reader.advance();
    assert_eq!((reader.position.line, reader.position.column), (1, 2));
    reader.advance();
    assert_eq!((reader.position.line, reader.position.column), (2, 1));
    assert_eq!(reader.current(), Some('B'));
    reader.advance();
    assert_eq!(reader.current(), None);
    let end = reader.position;
    reader.advance();
    assert_eq!(reader.position, end);
}

#[test]
fn whitespace_and_delimiters() {
    for character in [' ', '\t', '\n', '\r', ',', '\u{2003}', '\u{2028}'] {
        assert!(is_whitespace(character), "{character:?}");
        assert!(is_delimiter(character), "{character:?}");
    }
    for character in ['A', '1', ':', '\u{A0}', '\u{202F}'] {
        assert!(!is_whitespace(character), "{character:?}");
    }
    for character in ['(', ')', '[', ']', '{', '}', '"', ';'] {
        assert!(!is_whitespace(character), "{character:?}");
        assert!(is_delimiter(character), "{character:?}");
    }
    for character in ['A', '1', ':', '.', '-', '_'] {
        assert!(!is_delimiter(character), "{character:?}");
    }
}

#[test]
fn whitespace_and_comments_are_skipped() {
    for (source, position) in [
        ("   Hello", [1, 4]),
        ("\t\n  Hello", [2, 3]),
        (",,,Hello", [1, 4]),
        ("Hello", [1, 1]),
        ("; comment\n  Hello", [2, 3]),
        ("; first\n; second\nHello", [3, 1]),
    ] {
        let span = read_one(source).span;
        assert_eq!([span.start.line, span.start.column], position, "{source:?}");
    }
    for source in ["", "   ", "; comment", "  \n , ; only a comment\n  "] {
        assert_eq!(read(source), [], "{source:?}");
    }
}

#[test]
fn every_kind_of_line_break_starts_a_new_line() {
    for source in ["a\nb", "a\r\nb", "a\rb", "; c\nb", "; c\r\nb", "; c\rb"] {
        let forms = read(source);
        let span = forms.last().unwrap().span;
        assert_eq!(location(span), [2, 1, 2, 2], "{source:?}");
    }
    let forms = read("(a)\r\n\r\n(b)");
    assert_eq!(location(forms[1].span), [3, 1, 3, 4]);
}

#[test]
fn a_token_ends_at_a_delimiter() {
    assert_eq!(show_all("Gtk.Label :a"), ["Gtk.Label", ":a"]);
    assert_eq!(show_all("label\"Hello\""), ["label", "\"Hello\""]);
    assert_eq!(show_all("value; comment"), ["value"]);
    assert_eq!(show_all("(a\"b\")"), ["(a \"b\")"]);
}

// --- Atoms -----------------------------------------------------------------

#[test]
fn booleans_and_nil() {
    assert_eq!(kind("true"), NodeKind::Boolean(true));
    assert_eq!(kind("false"), NodeKind::Boolean(false));
    assert_eq!(kind("nil"), NodeKind::Nil);
}

#[test]
fn integers() {
    for (source, value) in [
        ("42", 42),
        ("-42", -42),
        ("0", 0),
        ("+42", 42),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
    ] {
        assert_eq!(kind(source), NodeKind::Integer(value), "{source}");
    }
}

#[test]
fn floats() {
    for (source, value) in [
        ("4.0", 4.0),
        ("-4.5", -4.5),
        (".5", 0.5),
        ("4.", 4.0),
        ("1.0e2", 100.0),
        ("1e5", 100000.0),
        ("1E5", 100000.0),
        ("1e-3", 0.001),
        ("-2e3", -2000.0),
        ("1.5e2", 150.0),
        ("0.0", 0.0),
        ("-0.0", 0.0),
        ("0e5", 0.0),
        ("0.0e-999", 0.0),
        ("1e308", 1e308),
        ("1e-320", 1e-320),
    ] {
        assert_eq!(kind(source), NodeKind::Float(value), "{source}");
    }
}

#[test]
fn symbols() {
    for name in [
        "Gtk.Label",
        "vertical",
        "my-callback",
        "a#b",
        "C#",
        "notify::default-width",
        // almost numbers
        "e5",
        "1e",
        "1e+",
        ".",
        "-",
        "+",
        "1.2.3",
        "+-1",
        "1e+-5",
        // f64 would accept these, but they are not numbers in Rasma
        "inf",
        "NaN",
        "infinity",
    ] {
        assert_eq!(kind(name), symbol(name));
    }
}

#[test]
fn valid_keywords() {
    for name in [
        "title",
        "default-width",
        "default_width",
        "h2",
        "Title",
        "a-",
        "a--b",
        "a_",
    ] {
        assert_eq!(kind(&format!(":{name}")), keyword(name));
    }
}

#[test]
fn invalid_keywords() {
    use KeywordProblem::*;
    for (source, problem) in [
        (":", Empty),
        ("::", DoubleColon),
        ("::title", DoubleColon),
        (":2fast", BadStart('2')),
        (":-foo", BadStart('-')),
        (":_foo", BadStart('_')),
        (":\u{639}", BadStart('\u{639}')),
        (":😀", BadStart('😀')),
        (":foo.bar", BadCharacter('.')),
        (":foo?", BadCharacter('?')),
        (":a:b", BadCharacter(':')),
    ] {
        let error = error(source);
        assert_eq!(error.kind, ErrorKind::InvalidKeyword(problem), "{source}");
        assert_eq!(error.span.text(source), source);
    }
    assert_eq!(location(error("\n  ::title").span), [2, 3, 2, 10]);
}

#[test]
fn numbers_out_of_range() {
    for source in [
        "9223372036854775808",
        "-9223372036854775809",
        "99999999999999999999",
    ] {
        assert_eq!(error(source).kind, ErrorKind::IntegerOutOfRange, "{source}");
    }
    assert_eq!(
        location(error("\n  99999999999999999999").span),
        [2, 3, 2, 23]
    );

    for source in ["1e999", "-1e999", "1.5e400"] {
        let expected = ErrorKind::FloatOutOfRange(FloatProblem::TooLarge);
        assert_eq!(error(source).kind, expected, "{source}");
    }
    for source in ["1e-999", "-1e-999", "2e-324", ".5e-999"] {
        let expected = ErrorKind::FloatOutOfRange(FloatProblem::TooSmall);
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn offsets_count_bytes_and_columns_count_characters() {
    // the emoji is four bytes but one column
    let forms = read("😀x next");
    assert_eq!(offsets(forms[0].span), [0, 5]);
    assert_eq!(location(forms[0].span), [1, 1, 1, 3]);
    assert_eq!(forms[1].span.text("😀x next"), "next");
    // a tab is one column
    assert_eq!(location(read_one("\tx").span), [1, 2, 1, 3]);
}

#[test]
fn atom_spans() {
    let span = read_one("\n  vertical").span;
    assert_eq!(offsets(span), [3, 11]);
    assert_eq!(location(span), [2, 3, 2, 11]);
}

// --- Strings ---------------------------------------------------------------

#[test]
fn strings() {
    for (source, text) in [
        (r#""Hello World""#, "Hello World"),
        (r#""""#, ""),
        (r#""a (b) ; c [d] , e""#, "a (b) ; c [d] , e"),
        (r#""say \"hi\"""#, "say \"hi\""),
        (r#""a\\b""#, "a\\b"),
        (r#""one\ntwo""#, "one\ntwo"),
        (r#""a\tb""#, "a\tb"),
        ("\"😀 hi\"", "😀 hi"),
        ("\"سڵاو\"", "سڵاو"),
    ] {
        let node = read_one(source);
        assert_eq!(node.kind, string(text));
        assert_eq!(offsets(node.span), [0, source.len()]);
        let end_column = source.chars().count() + 1;
        assert_eq!(location(node.span), [1, 1, 1, end_column], "{source}");
    }
    assert_eq!(location(read_one("\n  \"Hi\"").span), [2, 3, 2, 7]);
}

#[test]
fn unclosed_strings() {
    for (source, covered) in [
        ("\"Hello", "\"Hello"),
        ("\"Hello\nworld\"", "\"Hello"),
        ("\"Hello\r\nworld\"", "\"Hello"),
        ("\"Hello\rworld\"", "\"Hello"),
        ("\"", "\""),
        ("\"abc\\", "\"abc\\"),
        ("\"abc\\\ndef\"", "\"abc\\"),
    ] {
        let error = error(source);
        assert_eq!(error.kind, ErrorKind::UnclosedString, "{source:?}");
        assert_eq!(error.span.text(source), covered);
        assert_eq!(location(error.span), [1, 1, 1, covered.len() + 1]);
    }
}

#[test]
fn invalid_escapes() {
    for (source, character, covered) in [
        (r#""a\qb""#, 'q', r"\q"),
        // unicode escapes are not supported
        (r#""\u0041""#, 'u', r"\u"),
        ("\"\\😀\"", '😀', "\\😀"),
    ] {
        let error = error(source);
        assert_eq!(error.kind, ErrorKind::InvalidEscape { character });
        assert_eq!(error.span.text(source), covered);
    }
}

// --- Collections -----------------------------------------------------------

#[test]
fn collections() {
    for (source, shown) in [
        ("()", "()"),
        ("(a :b \"c\" 1)", "(a :b \"c\" 1)"),
        ("(a (b) [c] {:d 1})", "(a (b) [c] {:d 1})"),
        ("[]", "[]"),
        ("[1, 2]", "[1 2]"),
        ("{}", "{}"),
        ("{:a 1 :b 2}", "{:a 1, :b 2}"),
        ("(a, b ; a comment\n c)", "(a b c)"),
        ("(\"a)\" b)", "(\"a)\" b)"),
    ] {
        assert_eq!(show(&read_one(source)), shown);
    }
    assert_eq!(
        show_all("(using Gtk 4.0)\n(using Adw 1)"),
        ["(using Gtk 4.0)", "(using Adw 1)"]
    );
}

#[test]
fn collection_spans() {
    let node = read_one("(a\n  [b])");
    assert_eq!(offsets(node.span), [0, 9]);
    assert_eq!(location(node.span), [1, 1, 2, 7]);
    let NodeKind::List(items) = node.kind else {
        panic!("not a list")
    };
    assert_eq!(location(items[1].span), [2, 3, 2, 6]);
}

#[test]
fn unclosed_collections_point_at_the_innermost_opener() {
    for (source, collection, at) in [
        ("(a (b c)", Collection::List, [1, 1, 1, 2]),
        ("[1 2", Collection::Vector, [1, 1, 1, 2]),
        ("{:a 1", Collection::Map, [1, 1, 1, 2]),
        ("(a\n  (b c", Collection::List, [2, 3, 2, 4]),
    ] {
        let error = error(source);
        let suspect = None;
        let expected = ErrorKind::UnclosedCollection {
            collection,
            suspect,
        };
        assert_eq!(error.kind, expected);
        assert_eq!(location(error.span), at, "{source}");
    }
}

#[test]
fn indentation_hints_at_the_missing_closer() {
    // The place of the suspect's opener, and the line it should have ended on.
    for (source, expected) in [
        // A later closer was taken by the wrong list
        ("(a\n  :b (_ \"x\"\n  :c 1)", Some(([2, 6, 2, 7], 2))),
        ("(a\n  (b\n    1\n  (c))", Some(([2, 3, 2, 4], 3))),
        ("(a\r\n\t(b 1\r\n\t(c))", Some(([2, 2, 2, 3], 2))),
        // The first suspect wins
        ("(a\n  (b\n  (c\n  (d)", Some(([2, 3, 2, 4], 2))),
        // The unclosed list is the suspect itself
        ("(a\n  1\n\n; note\n(b)", Some(([1, 1, 1, 2], 2))),
        // Fine: indented further than the line the list starts on
        ("(a :b (_\n  \"x\")", None),
        // A complete form, or another kind of bracket, cannot be the cause
        ("(a\n1)\n(b", None),
        ("(a\n  [1\n  2]", None),
    ] {
        let ErrorKind::UnclosedCollection { suspect, .. } = error(source).kind else {
            panic!("{source:?} is not unclosed")
        };
        let found = suspect.map(|s| (location(s.opener), s.last_line));
        assert_eq!(found, expected, "{source:?}");
    }
}

#[test]
fn unexpected_closers() {
    for (source, column, character) in [
        (")", 1, ')'),
        ("a )", 3, ')'),
        ("(a) ]", 5, ']'),
        ("{}}", 3, '}'),
    ] {
        let error = error(source);
        assert_eq!(error.kind, ErrorKind::UnexpectedCloser { character });
        assert_eq!(location(error.span), [1, column, 1, column + 1]);
    }
}

#[test]
fn mismatched_closers() {
    for (source, found, opener_at, at) in [
        ("(a b]", ']', [1, 1, 1, 2], [1, 5, 1, 6]),
        ("[1 (2 3]", ']', [1, 4, 1, 5], [1, 8, 1, 9]),
    ] {
        let error = error(source);
        let ErrorKind::MismatchedCloser {
            collection: Collection::List,
            opener,
            found: actual,
        } = error.kind
        else {
            panic!("{source}: {error:?}")
        };
        assert_eq!(actual, found);
        assert_eq!(location(opener), opener_at);
        assert_eq!(location(error.span), at);
    }
}

#[test]
fn odd_maps() {
    let error = error("{:a 1 :b}");
    assert_eq!(error.kind, ErrorKind::OddMap { count: 3 });
    assert_eq!(location(error.span), [1, 1, 1, 10]);
}

#[test]
fn unsupported_syntax() {
    for (source, unsupported) in [
        ("#{1 2}", Unsupported::Hash),
        ("(a #_b)", Unsupported::Hash),
        ("\\a", Unsupported::Backslash),
        ("^:private", Unsupported::Caret),
    ] {
        let expected = ErrorKind::UnsupportedSyntax(unsupported);
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn errors_inside_collections_keep_their_kind() {
    for (source, code, column) in [
        ("(a \"b)", "unclosed-string", 4),
        ("(a ::b)", "invalid-keyword", 4),
        ("[1 99999999999999999999]", "integer-out-of-range", 4),
    ] {
        let error = error(source);
        assert_eq!(error.kind.code(), code);
        assert_eq!(error.span.start.column, column);
    }
}

#[test]
fn a_complete_example() {
    let source = r#"(using Gtk 4.0)
(using Adw 1)

(template MainWindow
  :extends Adw.ApplicationWindow
  :title "Hello, Rasma!"
  :default-width 600

  (Adw.ToolbarView
    (:top
      (Adw.HeaderBar))

    :content
      (Gtk.Box
        :orientation vertical
        :spacing 12
        (margins :all 18)

        (Gtk.Label
          :label (_ "Hello, Rasma!")
          :css-classes ["title-1"])

        (Gtk.Button
          :label (_ "Click Me")
          (on clicked on_clicked)))))"#;
    let trees: Vec<String> = read(source).iter().map(format_tree).collect();
    insta::assert_snapshot!(trees.join("\n"));
}

#[test]
fn deep_nesting() {
    let nested = |depth| format!("{}{}", "(".repeat(depth), ")".repeat(depth));
    assert!(read_all(&nested(128)).is_ok());
    let error = read_all(&nested(129)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::TooDeep { limit: 128 });
    assert_eq!(error.span.start.offset, 128);
    assert!(read_all(&"(".repeat(200_000)).is_err());
    // what is next to each other does not count
    assert!(read_all(&"(a (b))".repeat(200)).is_ok());
}

#[test]
fn a_name_before_a_bracket() {
    for (source, name) in [("_(\"a\")", "_"), ("(a on(b c))", "on")] {
        let error = error(source);
        let name = name.to_string();
        assert_eq!(error.span.text(source), name);
        assert_eq!(error.kind, ErrorKind::NameBeforeBracket { name });
    }
    // only a name is mistaken for a call
    for source in ["(a (b))", "(a)(b)", "(:a(b))", "(a 1(b))", "(a \"b\"(c))"] {
        assert!(read_all(source).is_ok(), "{source}");
    }
}

#[test]
fn an_apostrophe() {
    assert_eq!(error("'Save'").kind.code(), "unsupported-syntax");
    // inside a word or a string it is an ordinary character
    assert!(read_all("(a' \"it's\")").is_ok());
}
