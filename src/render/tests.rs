use super::*;
use crate::compiler::{check, compile};
use std::path::PathBuf;

/// The errors in `source`, checked against the GIR files in `tests/gir` if there
/// are no others.
fn errors(source: &str) -> Vec<Error> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gir");
    let path = [path];
    let errors = match compile(source, Some(&path)).model {
        Ok(model) => check(&model, &path).unwrap(),
        Err(errors) => errors,
    };
    assert!(!errors.is_empty(), "{source:?} has no errors");
    errors
}

fn render(source: &str) -> String {
    render_error(&errors(source)[0], source, Some("window.rsm"))
}

/// Adds the `(using Gtk 4.0)` every file needs at the end, so that it does
/// not change any line or column.
fn with_gtk(source: &str) -> String {
    format!("{source}\n(using Gtk 4.0)")
}

#[test]
fn a_message_shows_the_source() {
    assert_eq!(
        render("(Gtk.Label\n  :label \"Hello\n  :xalign 0)"),
        r#"-- UNCLOSED STRING -------------------------------------------------- window.rsm

I found the start of a string, but I never found the end:

2|   :label "Hello
            ^^^^^^

A string must end with a `"` on the same line. To put a line break inside a
string, write `\n`."#
    );
}

#[test]
fn a_message_can_show_two_places() {
    assert_eq!(
        render("(Gtk.Box\n  :spacing 12]"),
        "\
-- MISMATCHED BRACKET ----------------------------------------------- window.rsm

I was reading a list that starts here:

1| (Gtk.Box
   ^

I expected it to end with `)`, but I found `]`:

2|   :spacing 12]
                ^

A `(` must be closed by `)`."
    );
}

/// The excerpt of the first error: the source line and the carets.
fn excerpt_of(source: &str) -> [String; 2] {
    let text = render(source);
    let mut lines = text
        .lines()
        .skip_while(|line| !line.starts_with(|c: char| c.is_ascii_digit()));
    [lines.next(), lines.next()].map(|line| line.unwrap().to_string())
}

#[test]
fn a_span_over_several_lines_is_underlined_on_the_first() {
    assert_eq!(excerpt_of("{:a 1\n :b}"), ["1| {:a 1", "   ^^^^^"]);
}

#[test]
fn tabs_are_kept_in_the_padding() {
    assert_eq!(excerpt_of("(a\n\t::b)"), ["2| \t::b)", "   \t^^^"]);
    assert_eq!(excerpt_of("(a\t::b)"), ["1| (a\t::b)", "     \t^^^"]);
    let far_down = "\n".repeat(9) + "\t::b";
    assert_eq!(excerpt_of(&far_down), ["10| \t::b", "    \t^^^"]);
}

#[test]
fn long_text_is_wrapped() {
    let word = "x".repeat(39);
    assert_eq!(
        wrap(&format!("{word} {word} b")),
        format!("{word} {word}\nb")
    );
    assert_eq!(
        wrap(&format!("{word} {word}\nb")),
        format!("{word} {word}\nb")
    );
    // code is never broken, however long it is
    let code = format!("`({word} {word} {word})`,");
    assert_eq!(wrap(&format!("a {code} b")), format!("a\n{code}\nb"));
}

#[test]
fn an_emoji_is_one_column() {
    assert_eq!(excerpt_of("(a 😀 ::b)"), ["1| (a 😀 ::b)", "        ^^^"]);
}

#[test]
fn every_kind_of_line_break() {
    for source in ["(a\n  ::b)", "(a\r\n  ::b)", "(a\r  ::b)"] {
        assert_eq!(excerpt_of(source)[0], "2|   ::b)", "{source:?}");
    }
    assert_eq!(source_lines("a\nb\r\nc\rd\n"), ["a", "b", "c", "d", ""]);
    assert_eq!(source_lines("a\r\r\nb"), ["a", "", "b"]);
}

#[test]
fn the_header_fills_the_line() {
    let source = "(a ::b)";
    let with_file = render(source);
    let header = with_file.lines().next().unwrap();
    assert_eq!(header.len(), 80);
    assert!(header.starts_with("-- INVALID KEYWORD -") && header.ends_with(" window.rsm"));

    let without_file = render_error(&errors(source)[0], source, None);
    let header = without_file.lines().next().unwrap();
    assert_eq!(header.len(), 80);
    assert!(header.ends_with("--"));
}

#[test]
fn several_errors() {
    let source = with_gtk("(Gtk.Box :b)\n(Gtk.Box :d)\n(Gtk.Box :f)");
    let errors = errors(&source);
    let render = |max| {
        let more = Some("Use --max-errors.");
        let file = Some("x.rsm");
        render_errors(&errors, &source, &RenderOptions { file, max, more })
    };
    let count = |text: &str| text.matches("-- MISSING VALUE").count();

    assert_eq!(count(&render(None)), 3);
    assert!(!render(None).contains("not shown"));
    assert_eq!(count(&render(Some(2))), 2);
    assert!(render(Some(2)).ends_with("... and 1 more error not shown. Use --max-errors."));
    assert!(render(Some(1)).ends_with("... and 2 more errors not shown. Use --max-errors."));
}

/// The wording of every message. To accept a change on purpose, run the tests
/// with `INSTA_UPDATE=always` and look at the diff.
#[test]
fn every_message() {
    let reader_sources = [
        ":",
        "::a",
        ":2a",
        ":a.b",
        ":a?",
        "99999999999999999999",
        "1e999",
        "1e-999",
        "\"abc",
        "\"a\\qb\"",
        "(a",
        "[a",
        "{:a",
        "(a\n  1\n(b)",
        "(a\n  :b (_ \"x\"\n  :c 1)",
        ")",
        "(a]",
        "{:a}",
        "#_a",
        "\\a",
        "^a",
        "'Save'",
        "(Gtk.Label :label _(\"Hello\"))",
    ];
    let analyzer_sources = [
        // unexpected forms, one for each place
        "42",
        "(Gtk.Box 1)",
        "(Gtk.Box (:top 1))",
        "(Gtk.Box :b (:c))",
        "(Gtk.Box :b [:c])",
        "(Gtk.Box :b (:c))",
        "(Gtk.Box (tag x [a]))",
        "(Gtk.StringList (strings a))",
        "(Gtk.SizeGroup (widgets \"a\"))",
        "(Gtk.Box (styles [\"a\"]))",
        "(Gtk.Box (margins 12))",
        "(Gtk.Button (on clicked f after))",
        "(menu :id m \"x\")",
        "(menu :id m :a 1)",
        "(menu :id m (item 1))",
        // malformed forms
        "(using Gtk)",
        "(template)",
        "(Gtk.Box (on clicked))",
        "(Gtk.Box (tag))",
        "(Gtk.Box :b (_ 1))",
        "(Gtk.Box :b (bind x))",
        "(Gtk.Box :b (bind (lookup :x song)))",
        "(Gtk.Box :b (bind (try \"a\")))",
        "(Gtk.Box :b (bind (closure)))",
        "(menu)",
        "(menu :id m (section (item)))",
        "(Gtk.Box (margins))",
        "(Gtk.Box (layout))",
        "(Gtk.Box (accessibility))",
        "(Adw.Breakpoint (set box))\n(using Adw 1)",
        "(Gtk.StringList (strings))",
        "(Adw.Breakpoint (unset button))\n(using Adw 1)",
        "(translation-domain \"\")",
        "(Adw.AlertDialog (response :cancel \"Cancel\"))\n(using Adw 1)",
        "(Adw.Breakpoint (condition))\n(using Adw 1)",
        "(Adw.Breakpoint (condition (and :max-width 1)))\n(using Adw 1)",
        "(Gtk.SizeGroup (widgets))",
        "(Gtk.LevelBar (offsets))",
        "(Gtk.Scale (mark))",
        "(Gtk.Box (styles))",
        // misplaced forms
        "(Gtk.Box (using Adw 1))",
        "(Gtk.Box (menu :id m))",
        "(Gtk.Box :a (template T))",
        "(on clicked f)",
        "(tag x)",
        "(margins :all 1)",
        "(layout :column 1)",
        "(accessibility :label 1)",
        "(Gtk.Box (set a :b 1))",
        "(Gtk.Box (strings \"a\"))",
        "(Gtk.Box (widgets a))",
        "(Gtk.Box (offsets :low 0.3))",
        "(Gtk.Box (mark 0))",
        "(Gtk.Box (translation-domain \"org.example.App\"))",
        "(Gtk.Box (unset button :child))",
        "(Gtk.Box (response cancel \"Cancel\"))",
        "(Gtk.Box (condition :max-width 500sp))",
        "(or :max-width 500sp)",
        "(styles \"a\")",
        "(_ \"x\")",
        "(bind a :b)",
        "(Gtk.Label :label (lookup song :title))",
        "(Gtk.Label :label (try (lookup song :title) \"Untitled\"))",
        "(Gtk.Label :label (closure now :returns string))",
        // misspelt forms
        "(Gtk.StringList (string \"this\" \"and\" \"that\"))",
        "(menu :id m (itm :label \"Open\"))",
        // values and options
        "()",
        "(\"a\")",
        "(Gtk.Box :b)",
        "(Gtk.Box\n  :spacing\n  (margins :all 3))",
        "(Gtk.Box :orientation :vertical)",
        "(Gtk.Box spacing 6)",
        "(Gtk.Box :id \"x\")",
        "(Gtk.Label :label (_ \"x\" :context 1))",
        "(Gtk.Button (on clicked f :after 1))",
        "(Gtk.Box (margins :all \"x\"))",
        "(Gtk.LevelBar (offsets :low -1))",
        "(Gtk.LevelBar (offsets :low 1 :low 2))",
        "(Gtk.Box (tag x :a [1]))",
        "(menu :id m (item :a [x]))",
        "(Gtk.Button\n  (on clicked f :afte true))",
        "(Gtk.Button (on clicked f :zzzzzz true))",
        "(Gtk.Label :label (bind (lookup song :title) :inverted true))",
        "(Gtk.Label :label (bind song.title))",
        "(Gtk.Label :label (bind template :item :title))",
        "(Gtk.Label :label (bind (lookup row :item title)))",
        "(Gtk.Label :label (bind (try (lookup song :title) untitled)))",
        "(Gtk.Label :label (bind (closure shout title :returns string)))",
        "(Gtk.Label :label (bind (closure now)))",
        "(Gtk.Label :label (bind (closure now :returns String)))",
        "(Gtk.Label :label (bind (lookup row :item :as app.Song)))",
        "(Gtk.Label :label (bind (lookup row :item :as app.Song :as app.Album :title)))",
        "(Gtk.Label :label (bind (lookup row :item :as)))",
        "(Gtk.Label :label (bind (lookup row :item :as 12 :title)))",
        "(Gtk.Label :label (bind (closure now :returns)))",
        "(template Window :extends)",
        "(Gtk.Label :id)",
        "(Gtk.DropDown :expression (lookup this :name))",
        "(Gtk.ToggleButton :action-target light)",
        "(menu :id m (item :target 3000000000))",
        "(Gtk.Box :spacing (bind (try 3000000000 1)))",
        "(Gtk.Box (accessibility :level 1 :level 2))",
        "(Gtk.Box (accessibility :labeled-by title))",
        "(Gtk.Box (accessibility :tooltip \"Close\"))",
        "(Gtk.Box (accessibility :labelled-by [title subtitle]))",
        "(Adw.Breakpoint (condition \"max-width: 500sp\"))\n(using Adw 1)",
        "(Adw.Breakpoint (condition :max-widht 500sp))\n(using Adw 1)",
        "(Adw.Breakpoint (condition :max-width 500em))\n(using Adw 1)",
        "(Adw.Breakpoint (condition :min-aspect-ratio 1.5))\n(using Adw 1)",
        "(Adw.Breakpoint (condition :min-width 400sp :max-width 800sp))\n(using Adw 1)",
        "(Adw.Breakpoint :condition \"max-width: 500sp\")\n(using Adw 1)",
        "(Adw.Breakpoint\n  (condition :max-width 1)\n  (condition :max-height 1))\n(using Adw 1)",
        "(Adw.AlertDialog (response a \"A\" :appearance destrutive))\n(using Adw 1)",
        "(Gtk.Scale (mark 0 :position botom))",
        "(Adw.AlertDialog\n  (response ok \"Yes\")\n  (response ok \"No\"))\n(using Adw 1)",
        "(Gtk.SizeGroup (widgets a b a))\n(Gtk.Box :id a)\n(Gtk.Box :id b)",
        "(Gtk.SizeGroup (widgets a b))\n(Gtk.Box :id a (Gtk.Label :id b))",
        "(Gtk.Box :b nil)",
        "(Adw.Breakpoint (unset button :child 1))\n(using Adw 1)",
        "(Adw.Breakpoint (unset button :child :child))\n(using Adw 1)",
        "(Gtk.StringList :strings [\"Violin\" (_ \"Harp\")])",
        "(Gtk.Box :b {:c 1})",
        "(using Gtk 3.0)",
        // duplicates
        "(using Gtk 4.0)",
        "(template T :extends Gtk.Box :extends Gtk.Window)",
        "(Gtk.Label :id a :id b)",
        "(Gtk.Box\n  (Gtk.Label :id title)\n  (Gtk.Label :id title))",
        "(Gtk.Box :b 1 :b 2)",
        "(Gtk.Box\n  :margin-top 4\n  (margins :all 12))",
        "(Gtk.Box (margins :top 1) (margins :all 2))",
        "(Gtk.Box (margins :all 1 :all 2))",
        "(Adw.Breakpoint (set a :b 1 :b 2))\n(using Adw 1)",
        "(Gtk.Box (tag x :a 1 :a 2))",
        "(menu :id m\n  (section\n    (item :label \"About\"\n          :label \"Info\")))",
        "(menu :id m (section :a 1 :a 2))",
        "(menu :id m (submenu :a 1 :a 2))",
        "(translation-domain \"a\")\n(translation-domain \"b\")",
        "(template A :extends Gtk.Box)\n(template B :extends Gtk.Box)",
        "(Gtk.BuilderListItemFactory\n  (template Gtk.ListItem)\n  (template Gtk.ListItem))",
        // list items
        "(Gtk.BuilderListItemFactory\n  (template Gtk.Box))",
        "(Gtk.BuilderListItemFactory\n  (template Gtk.ListItem\n    (Gtk.Label)))",
        "(Gtk.BuilderListItemFactory\n  (template Gtk.ColumnViewRow\n    (Gtk.Label)))",
        // names
        "(Gtk.Label :id template)",
        "(Gtk.Label :id this)",
        "(Gtk.Box (tag a/b))",
        "(Gtk.Box\n  (Label :label \"Hi\"))",
        "(Zzzzzz)",
        "(Gtk/Box)",
        "(Gtk.Button (clicked save_file))",
        "(Adw.ToolbarView (top (Gtk.Label)))\n(using Adw 1)",
        "(gtk.Box)",
        "(using app 1)",
        "(template T :extends Window)",
        "(template app.X)",
        "(Gtk.Label :label (bind nobody :x))",
        "(Gtk.Box :id box)\n(Adw.Breakpoint\n  (set bax :orientation vertical))\n(using Adw 1)",
        "(Gtk.Label :label (bind template :x))",
        "(Gtk.Label :label (bind this :x))",
    ];
    // these need the GIR files
    let checker_sources = [
        "(Gtk.Bxo)",
        "(Gtk.Zzzzzz)",
        "(Gtk.Label :lable \"Hi\")",
        "(Gtk.Adjustment (margins :all 12))",
        "(Gtk.Adjustment (styles \"pill\"))",
        "(Gtk.SingleSelection :selected-item song)",
        "(Gtk.Button (on clickd f))",
        "(Gtk.Label (on notify::lable f))",
        "(Gtk.Button (on clicked::twice f))",
        "(Gtk.Box :spacing \"twelve\")",
        "(Gtk.Box :spacing \"12\")",
        "(Gtk.Label :visible \"true\")",
        "(Gtk.Label :zzzzzz 1)",
        "(Gtk.Box :margins 12)",
        "(Gtk.Button :clicked save_file)",
        "(Gtk.Button (on zzzzzz f))",
        "(Gtk.Box :spacing 12.5.3)",
        "(Gtk.Label :visible 1)",
        "(Gtk.Label :halign (menu))",
        "(Gtk.Label :halign strat)",
        "(Gtk.Label :halign 1)",
        "(Gtk.Entry :input-hints spellcheck|lowercas)",
        "(Gtk.Entry :border (Gtk.Box))",
        "(Gtk.Label :label (Gtk.Box))",
        "(Gtk.Box\n  :spacing\n  (Gtk.Label :label \"a\"))",
        "(Gtk.Scale :adjustment 1)",
        "(Gtk.Label :id volume)\n(Gtk.Scale :adjustment volume)",
        "(Gtk.Adjustment :id volume)\n(Gtk.Scale :adjustment volum)",
        "(Gtk.SingleSelection :id s)\n(Gtk.Label :label (bind (lookup s :selected-item :title)))",
    ];

    let mut messages: Vec<String> = reader_sources.iter().map(|s| render(s)).collect();
    messages.push(render(&"(a\n".repeat(129)));
    messages.extend(analyzer_sources.iter().map(|s| render(&with_gtk(s))));
    messages.extend(checker_sources.iter().map(|s| render(&with_gtk(s))));
    messages.push(render("(Gtk.Window\n  :title \"Hello\")"));
    messages.push(render(&with_gtk("(Adw.Bin)")));
    messages.push(render(&with_gtk("(GtkSource.View)")));
    insta::assert_snapshot!(messages.join("\n\n\n"));
}

#[test]
fn gir_files_that_cannot_be_loaded() {
    let versions = ["1.0".to_string(), "0.9".to_string()];
    let messages = [
        LoadError::NotFound {
            file: "Adw-1.9.gir".to_string(),
        },
        LoadError::VersionConflict {
            library: "Base".to_string(),
            versions,
        },
        LoadError::Unreadable {
            path: PathBuf::from("a/Base-1.0.gir"),
            error: std::io::Error::other("no permission"),
        },
    ];
    let messages = messages.each_ref().map(render_load_error);
    insta::assert_snapshot!(messages.join("\n\n\n"));
}

#[test]
fn the_article_of_a_type() {
    assert_eq!(type_phrase("Gtk.Box"), "a `Gtk.Box`");
    assert_eq!(type_phrase("Adw.Bin"), "an `Adw.Bin`");
}

#[test]
fn every_warning() {
    let source = "(using Gtk 4.0)\n(using Adw 1)\n(Gtk.Label :label \"Say \\\"hi\\\"\")\n(Gtk.Label :label \"b\")";
    let warnings = crate::linter::lint(&compile(source, None).model.unwrap());
    let options = RenderOptions {
        file: Some("window.rsm"),
        max: Some(2),
        more: Some("Use --max-errors."),
    };
    insta::assert_snapshot!(render_warnings(&warnings, source, &options));
}

#[test]
fn a_long_list_of_values_is_cut_off() {
    let known = |count| (0..count).map(|n| n.to_string()).collect::<Vec<_>>();
    assert!(choices(&known(12)).ends_with("`10` or `11`"));
    assert!(choices(&known(13)).ends_with("`11` and 1 other"));
    assert!(choices(&known(14)).ends_with("`11` and 2 others"));
}
