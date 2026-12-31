use std::path::PathBuf;

use crate::compiler::{self, compile};
use crate::error::{Error, ErrorKind, FoundValue, PropertyType, Usage};
use crate::syntax::Form;

/// Checks `source` against the small GIR files in `tests/gir`, which are not
/// the real ones.
fn errors(source: &str) -> Vec<Error> {
    let source = format!("{source}\n(using Gtk 4.0)");
    let model = compile(&source, None).model;
    let model = model.unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gir");
    compiler::check(&model, &[path]).unwrap()
}

/// The code of each error, and the source it points at.
fn found(source: &str) -> Vec<(&'static str, &str)> {
    errors(source)
        .iter()
        .map(|error| (error.kind.code(), error.span.text(source)))
        .collect()
}

fn accepts(sources: &[&str]) {
    for source in sources {
        assert_eq!(found(source), [], "{source}");
    }
}

/// Checks that each source has one error, at the text next to it.
fn reports(code: &str, cases: &[(&str, &str)]) {
    for (source, at) in cases {
        assert_eq!(found(source), [(code, *at)], "{source}");
    }
}

#[test]
fn types() {
    reports(
        "unknown-type",
        &[
            ("(Gtk.Bxo)", "Gtk.Bxo"),
            ("(Gtk.Box (Gtk.Lable))", "Gtk.Lable"),
            ("(Gtk.Box (:top (Gtk.Lable)))", "Gtk.Lable"),
            ("(Gtk.Button :child (Gtk.Lable))", "Gtk.Lable"),
            ("(template T :extends Gtk.Bxo)", "Gtk.Bxo"),
            // an enum is not something to make an object of
            ("(Gtk.Align)", "Gtk.Align"),
            (
                "(Gtk.Label :label (bind (lookup this :as Gtk.Bxo :spacing)))",
                "Gtk.Bxo",
            ),
            (
                "(Gtk.Label :label (bind (closure f :returns Gtk.Bxo)))",
                "Gtk.Bxo",
            ),
            (
                "(Gtk.BuilderListItemFactory (template Gtk.ListItem :child (Gtk.Bxo)))",
                "Gtk.Bxo",
            ),
        ],
    );
    accepts(&["(app.Bxo)", "(Gtk.Box)", "(template T :extends app.Bxo)"]);
}

#[test]
fn properties() {
    reports(
        "unknown-property",
        &[
            ("(Gtk.Label :lable \"a\")", ":lable"),
            ("(Gtk.Box (Gtk.Label :lable \"a\"))", ":lable"),
            ("(Gtk.Box :label \"a\")", ":label"),
            // written with the wrong separator
            ("(Gtk.Box :margin_top 1)", ":margin_top"),
            ("(template Gtk.ListItem :chlid 1)", ":chlid"),
            (
                "(Gtk.BuilderListItemFactory (template Gtk.ListItem :chlid 1))",
                ":chlid",
            ),
        ],
    );
    accepts(&[
        "(Gtk.Label :label \"a\")",
        // inherited, also from another library
        "(Gtk.Label :halign start :name \"a\")",
        // nothing is known about these
        "(app.Label :lable \"a\")",
        "(Gtk.Unloaded :lable \"a\")",
        // a template can have properties of its own
        "(template T :extends Gtk.Label :lable \"a\")",
        "(template T :lable \"a\")",
    ]);
}

#[test]
fn an_unknown_type_has_no_unknown_properties() {
    let source = "(Gtk.Lable :label \"a\" (Gtk.Bxo))";
    let expected = [("unknown-type", "Gtk.Lable"), ("unknown-type", "Gtk.Bxo")];
    assert_eq!(found(source), expected);
}

#[test]
fn errors_are_in_source_order() {
    let source = "(Gtk.Box (Gtk.Bxo) :lable 1)";
    let expected = [("unknown-type", "Gtk.Bxo"), ("unknown-property", ":lable")];
    assert_eq!(found(source), expected);
}

#[test]
fn suggestions() {
    for (name, expected) in [
        ("lable", Some("label")),
        ("margin_top", Some("margin-top")),
        ("zzzzzz", None),
    ] {
        let error = errors(&format!("(Gtk.Label :{name} 1)")).remove(0);
        let ErrorKind::UnknownProperty { suggestion, .. } = error.kind else {
            panic!("{error:?}")
        };
        assert_eq!(suggestion.as_deref(), expected);
    }
    let error = errors("(Gtk.Bxo)").remove(0);
    let ErrorKind::UnknownType { suggestion, .. } = error.kind else {
        panic!("{error:?}")
    };
    assert_eq!(suggestion.as_deref(), Some("Gtk.Box"));
}

#[test]
fn signals_written_as_properties() {
    for (name, expected) in [
        ("clicked", Some("clicked")),
        ("on-clicked", Some("clicked")),
        ("on-lable", None),
    ] {
        let error = errors(&format!("(Gtk.Button :{name} save)")).remove(0);
        let ErrorKind::UnknownProperty { signal, .. } = error.kind else {
            panic!("{error:?}")
        };
        assert_eq!(signal.as_deref(), expected);
    }
}

/// `margins` sets four properties, but it is one mistake.
#[test]
fn a_shorthand_form_is_reported_once() {
    let error = errors("(Gtk.Adjustment (margins :all 1))");
    assert_eq!(error.len(), 1);
    assert_eq!(
        error[0].kind,
        ErrorKind::UnknownProperty {
            type_name: "Gtk.Adjustment".to_string(),
            property: "margin-top".to_string(),
            usage: Usage::Shorthand(Form::Margins),
            suggestion: None,
            signal: None,
        }
    );
}

#[test]
fn properties_of_other_objects() {
    let label = "(Gtk.Label :id a)\n";
    for (source, at) in [
        ("(Gtk.Label :label (bind a :lable))", ":lable"),
        ("(Gtk.Label :label (bind (lookup a :lable)))", ":lable"),
        (
            "(Gtk.Label :label (bind (try (lookup a :lable) \"b\")))",
            ":lable",
        ),
        (
            "(Gtk.Label :label (bind (closure f (lookup a :lable) :returns string)))",
            ":lable",
        ),
        ("(Gtk.StringFilter :expression (lookup a :lable))", ":lable"),
        (
            "(Gtk.Label :label (bind (lookup this :as Gtk.Label :lable)))",
            ":lable",
        ),
        (
            "(Gtk.Label :label (bind (lookup (closure f :returns Gtk.Label) :lable)))",
            ":lable",
        ),
    ] {
        let source = format!("{label}{source}");
        assert_eq!(found(&source), [("unknown-property", at)], "{source}");
    }
    // there is no `Adw` in the test files, so this is the tag of a setter
    let setter = "(Gtk.Box (tag setter :object a :property lable \"x\"))";
    let source = format!("{label}{setter}");
    assert_eq!(found(&source), [("unknown-property", "lable")]);
}

#[test]
fn a_lookup_uses_the_declared_type() {
    let source = |steps| {
        format!("(Gtk.SingleSelection :id s)\n(Gtk.Label :label (bind (lookup s {steps})))")
    };
    assert_eq!(
        errors(&source(":selected-item :string"))[0].kind,
        ErrorKind::UnknownProperty {
            type_name: "Base.Object".to_string(),
            property: "string".to_string(),
            usage: Usage::Lookup,
            suggestion: None,
            signal: None,
        }
    );
    accepts(&[
        &source(":selected-item"),
        &source(":selected-item :as Gtk.StringObject :string"),
        &source(":selected-item :as app.Song :title"),
    ]);
}

#[test]
fn the_template_is_known_by_what_it_extends() {
    accepts(&[
        "(template T :extends Gtk.Box (Gtk.Label :label (bind template :spacing)))",
        "(template T :extends Gtk.Box (Gtk.Label :label (bind template :own)))",
    ]);
    // the template of a list item is a document of its own
    let source = "(template T :extends Gtk.Box
  (Gtk.BuilderListItemFactory
    (template Gtk.ListItem
      :child (Gtk.Label :label (bind template :spacing)))))";
    assert_eq!(found(source), [("unknown-property", ":spacing")]);
}

#[test]
fn values() {
    reports(
        "wrong-property-value",
        &[
            ("(Gtk.Box :spacing \"twelve\")", "\"twelve\""),
            ("(Gtk.Box :spacing \"12\")", "\"12\""),
            ("(Gtk.Box :spacing twelve)", "twelve"),
            ("(Gtk.Box :spacing 12.5.3)", "12.5.3"),
            ("(Gtk.Box :spacing 12.5)", "12.5"),
            ("(Gtk.Box :spacing true)", "true"),
            ("(Gtk.Box :spacing (_ \"a\"))", "(_ \"a\")"),
            ("(Gtk.Box :spacing [1])", "[1]"),
            ("(Gtk.Entry :invisible-char \"ab\")", "\"ab\""),
            ("(Gtk.Label :xalign \"a\")", "\"a\""),
            ("(Gtk.Label :visible 1)", "1"),
            ("(Gtk.Label :visible yes)", "yes"),
            ("(Gtk.Label :label (Gtk.Box))", "(Gtk.Box)"),
            ("(Gtk.Label :label (menu))", "(menu)"),
            ("(Gtk.Label :halign (Gtk.Box))", "(Gtk.Box)"),
            ("(Gtk.Scale :adjustment (Gtk.Box))", "(Gtk.Box)"),
            ("(Gtk.Scale :adjustment 1)", "1"),
            ("(template T :extends Gtk.Box :spacing \"a\")", "\"a\""),
            (
                "(Gtk.Box :id a (tag setter :object a :property spacing \"b\"))",
                "\"b\"",
            ),
        ],
    );
    accepts(&[
        "(Gtk.Box :spacing -1)",
        "(Gtk.Entry :invisible-char \"*\")",
        "(Gtk.Entry :invisible-char 42)",
        "(Gtk.Label :xalign 1)",
        "(Gtk.Label :xalign 0.5)",
        "(Gtk.Label :visible false)",
        // everything here can be text
        "(Gtk.Label :label a)",
        "(Gtk.Label :label 1)",
        "(Gtk.Label :label (_ \"a\"))",
        "(Gtk.Label :label [\"a\" \"b\"])",
        "(Gtk.Label :css-classes [\"a\" \"b\"])",
        "(Gtk.Label :halign start)",
        // an object of a class that inherits from the right one
        "(Gtk.Button :child (Gtk.Box))",
        "(Gtk.Adjustment :id a)\n(Gtk.Scale :adjustment a)",
        // nothing is known about these
        "(Gtk.Button :child (app.Box))",
        "(Gtk.Button :child (Gtk.Unloaded))",
        "(app.Box :spacing \"a\")",
        // a binding can convert the value
        "(Gtk.Label :id a)\n(Gtk.Box :spacing (bind a :label))",
        "(Gtk.Box :id a (tag setter :object a :property spacing))",
    ]);
}

/// Where a property holds an object, a name is the id of one.
#[test]
fn ids() {
    reports(
        "unknown-id",
        &[
            ("(Gtk.Scale :adjustment nope)", "nope"),
            ("(Gtk.Scale :adjustment \"nope\")", "\"nope\""),
            ("(template T :extends Gtk.Scale :adjustment nope)", "nope"),
            (
                "(Gtk.Scale :id a (tag setter :object a :property adjustment nope))",
                "nope",
            ),
            // the template of a list item is a document of its own
            (
                "(Gtk.Label :id a (Gtk.BuilderListItemFactory (template Gtk.ListItem :child a)))",
                "a",
            ),
        ],
    );
    reports(
        "wrong-property-value",
        &[
            ("(Gtk.Label :id l (Gtk.Scale :adjustment l))", "l"),
            (
                "(template T :extends Gtk.Box (Gtk.Scale :adjustment template))",
                "template",
            ),
            ("(Gtk.Button :child (_ \"a\"))", "(_ \"a\")"),
        ],
    );
    accepts(&[
        // the object can come later, and inherit from the right type
        "(Gtk.Button :child a)\n(Gtk.Label :id a)",
        "(template T :extends Gtk.Box (Gtk.Button :child template))",
        // it can have interfaces that its parent does not have
        "(template T :extends Gtk.Box (Gtk.Shortcut :target template))",
        // nothing is known about the types of these
        "(app.Box :id a)\n(Gtk.Button :child a)",
        "(menu :id a)\n(Gtk.Button :child a)",
        // GTK makes an object from these
        "(Gtk.Shortcut :trigger \"<Control>s\")",
    ]);
}

/// The next child is taken for the value that is missing.
#[test]
fn a_child_in_the_place_of_a_value() {
    let source = "(Gtk.Box :spacing (Gtk.Label))";
    let error = errors(source).remove(0);
    let ErrorKind::WrongPropertyValue {
        key,
        expected,
        found,
        ..
    } = error.kind
    else {
        panic!("{error:?}")
    };
    assert_eq!(key.text(source), ":spacing");
    assert_eq!(expected, PropertyType::Integer);
    assert_eq!(found, FoundValue::Object("Gtk.Label".to_string()));
}

#[test]
fn read_only_properties() {
    reports(
        "read-only-property",
        &[
            ("(Gtk.StringObject :string \"a\")", ":string"),
            ("(Gtk.StringObject :string 1.5)", ":string"),
            (
                "(Gtk.Label :id l)\n(Gtk.StringObject :string (bind l :label))",
                ":string",
            ),
            (
                "(Gtk.StringObject :id a)\n(Gtk.Box (tag setter :object a :property string \"b\"))",
                "string",
            ),
            (
                "(Gtk.StringObject :id a)\n(Gtk.Box (tag setter :object a :property string))",
                "string",
            ),
        ],
    );
    // reading is fine
    accepts(&["(Gtk.StringObject :id a)\n(Gtk.Label :label (bind a :string))"]);
}

#[test]
fn forms_that_only_a_widget_can_have() {
    reports(
        "not-a-widget",
        &[
            ("(Gtk.Adjustment (styles \"a\"))", "(styles \"a\")"),
            ("(Gtk.Adjustment (layout :a 1))", "(layout :a 1)"),
            (
                "(Gtk.Adjustment (accessibility :label \"a\"))",
                "(accessibility :label \"a\")",
            ),
        ],
    );
    accepts(&[
        "(Gtk.Box (styles \"a\") (layout :a 1) (accessibility :label \"a\"))",
        "(template T :extends Gtk.Box (styles \"a\"))",
        "(app.Thing (styles \"a\"))",
        "(Gtk.Unloaded (styles \"a\"))",
    ]);
}

#[test]
fn signals() {
    reports(
        "unknown-signal",
        &[
            ("(Gtk.Button (on clickd f))", "clickd"),
            ("(Gtk.Box (on clicked f))", "clicked"),
            ("(Gtk.Adjustment (on value_changed f))", "value_changed"),
            ("(Gtk.Button (on clickd::x f))", "clickd::x"),
        ],
    );
    reports(
        "unknown-property",
        &[("(Gtk.Label (on notify::lable f))", "notify::lable")],
    );
    reports(
        "signal-detail",
        &[("(Gtk.Button (on clicked::x f))", "clicked::x")],
    );
    accepts(&[
        "(Gtk.Button (on clicked f))",
        "(Gtk.Button (on answered::yes f))",
        // inherited, also from another library
        "(Gtk.Button (on destroy f) (on notify f) (on notify::label f))",
        // a template can have signals of its own
        "(template T :extends Gtk.Button (on clickd f) (on notify::own f))",
        "(app.Button (on clickd f))",
    ]);
}

#[test]
fn a_type_without_its_library() {
    let suggestions = |name: &str| {
        // the version of `Base` that `Gtk` uses too
        let source = format!("(using Gtk 4.0)\n(using Widgets 1.0)\n({name})");
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gir");
        let mut errors = compile(&source, Some(&[path])).model.unwrap_err();
        match errors.remove(0).kind {
            ErrorKind::InvalidTypeName { suggestions, .. } => suggestions,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(suggestions("Label"), ["Gtk.Label"]);
    assert_eq!(suggestions("label"), ["Gtk.Label"]);
    assert_eq!(suggestions("GtkLabel"), ["Gtk.Label"]);
    assert_eq!(suggestions("Lable"), ["Gtk.Label"]);
    // two libraries have one
    assert_eq!(suggestions("Button"), ["Gtk.Button", "Widgets.Button"]);
    // a library that is not declared
    assert_eq!(suggestions("Named"), [""; 0]);
    assert_eq!(suggestions("Zzzzzz"), [""; 0]);
}

#[test]
fn enum_values() {
    reports(
        "unknown-choice",
        &[
            ("(Gtk.Box :halign strat)", "strat"),
            ("(Gtk.Box :halign \"strat\")", "\"strat\""),
            ("(Gtk.Box :halign Start)", "Start"),
            ("(Gtk.Box :halign baseline_fill)", "baseline_fill"),
            // an enum has one value
            ("(Gtk.Box :halign start|start)", "start|start"),
            ("(Gtk.Entry :input-hints spellchek)", "spellchek"),
            ("(Gtk.Entry :input-hints none|x)", "none|x"),
            (
                "(Gtk.Box :id a (tag setter :object a :property halign strat))",
                "strat",
            ),
            ("(template T :extends Gtk.Box :halign strat)", "strat"),
        ],
    );
    reports(
        "wrong-property-value",
        &[
            ("(Gtk.Box :halign 1)", "1"),
            ("(Gtk.Box :halign true)", "true"),
            ("(Gtk.Box :halign [start])", "[start]"),
        ],
    );
    accepts(&[
        "(Gtk.Box :halign start)",
        "(Gtk.Box :halign \"start\")",
        "(Gtk.Box :halign baseline-fill)",
        "(Gtk.Box :halign GTK_ALIGN_START)",
        "(Gtk.Entry :input-hints spellcheck)",
        "(Gtk.Entry :input-hints spellcheck|lowercase)",
        "(Gtk.Entry :input-hints \"spellcheck | lowercase\")",
        "(app.Box :halign strat)",
    ]);
}

#[test]
fn a_misspelt_enum_value_is_suggested() {
    for (name, expected) in [("strat", "start"), ("baseline_fill", "baseline-fill")] {
        let error = errors(&format!("(Gtk.Box :halign {name})")).remove(0);
        let ErrorKind::UnknownChoice { suggestion, .. } = error.kind else {
            panic!("{error:?}")
        };
        assert_eq!(suggestion.as_deref(), Some(expected));
    }
}
