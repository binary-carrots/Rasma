use super::*;
use crate::error::AttributeOwner;
use crate::error::Guess;
use crate::model::{Body, MenuChild, Object, ScalarKind, TagContent, Template, TypeName, Value};
use crate::reader::read_all;

// --- Helpers ---------------------------------------------------------------

/// Analyzes `source` exactly as written.
fn analyze_raw(source: &str) -> Result<Model, Vec<Error>> {
    let forms = read_all(source).unwrap_or_else(|error| panic!("{source}: {error:?}"));
    analyze(&forms, source)
}

/// Analyzes `source`, declaring Gtk and Adw if it does not, so that tests
/// about other things can use their types. The declarations go at the end, so
/// that they do not change any line or column.
fn analyze_source(source: &str) -> Result<Model, Vec<Error>> {
    let mut source = source.to_string();
    for (library, version) in [("Gtk", "4.0"), ("Adw", "1")] {
        if !source.contains(&format!("(using {library}")) {
            source.push_str(&format!("\n(using {library} {version})"));
        }
    }
    analyze_raw(&source)
}

fn model(source: &str) -> Model {
    analyze_source(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"))
}

fn errors(source: &str) -> Vec<Error> {
    match analyze_source(source) {
        Ok(_) => panic!("{source} has no errors"),
        Err(errors) => errors,
    }
}

/// The error in `source`, which must be the only one.
fn error(source: &str) -> Error {
    let mut errors = errors(source);
    assert_eq!(errors.len(), 1, "{source}: {errors:?}");
    errors.remove(0)
}

fn codes(source: &str) -> Vec<&'static str> {
    errors(source).iter().map(|e| e.kind.code()).collect()
}

fn check_first(cases: &[(&str, ErrorKind)]) {
    for (source, expected) in cases {
        assert_eq!(errors(source)[0].kind, *expected, "{source}");
    }
}

fn location(span: Span) -> [usize; 4] {
    [
        span.start.line,
        span.start.column,
        span.end.line,
        span.end.column,
    ]
}

/// The first object of `source`.
fn object(source: &str) -> Object {
    model(source).objects.remove(0)
}

fn template(source: &str) -> Template {
    model(source).template.expect("no template")
}

/// The items of a list as EDN, for comparing with text.
fn printed<T>(items: &[T], to_edn: impl Fn(&T) -> crate::edn::Edn) -> Vec<String> {
    items.iter().map(|item| to_edn(item).to_string()).collect()
}

/// The properties as `name value`, with the value as EDN.
fn properties(body: &Body) -> Vec<String> {
    body.properties
        .iter()
        .map(|p| format!("{} {}", p.name, p.value.to_edn()))
        .collect()
}

fn property_names(body: &Body) -> Vec<&str> {
    body.properties.iter().map(|p| p.name.as_str()).collect()
}

fn types(objects: &[Object]) -> Vec<&str> {
    objects.iter().map(|o| o.type_name.name.as_str()).collect()
}

fn library_and_name(name: &TypeName) -> (Option<&str>, &str) {
    (name.library.as_deref(), &name.name)
}

// --- Declarations ----------------------------------------------------------

#[test]
fn using_keeps_the_version_as_written() {
    let model = model("(using Gtk 4.0)\n(using Adw 1)");
    let usings: Vec<(&str, &str)> = model
        .usings
        .iter()
        .map(|using| (using.library.as_str(), using.version.as_str()))
        .collect();
    assert_eq!(usings, [("Gtk", "4.0"), ("Adw", "1")]);
}

#[test]
fn malformed_using() {
    for source in [
        "(using Gtk)",
        "(using \"Gtk\" 4.0)",
        "(using Gtk four)",
        "(using Gtk 4.0 5)",
        "(using)\n(using Gtk 4.0)",
    ] {
        let expected = ErrorKind::MalformedForm(Form::Using);
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn a_library_can_only_be_declared_once() {
    let error = error("(using Gtk 4.0)\n(using Gtk 3.0)\n(Gtk.Box)");
    assert_eq!(error.kind.code(), "duplicate-using");
    assert_eq!(location(error.span)[..2], [2, 1]);
}

#[test]
fn the_gtk_version_must_be_4_0() {
    model("(using Gtk 4.0)\n(Gtk.Box)");
    for version in ["3.0", "4", "4.10", "5.0"] {
        // The only error: Gtk is still declared, so it is not missing.
        let error = error(&format!("(using Gtk {version})\n(Gtk.Box)"));
        let version = version.to_string();
        assert_eq!(error.kind, ErrorKind::UnsupportedGtkVersion { version });
        assert_eq!(location(error.span)[..2], [1, 1]);
    }
}

#[test]
fn libraries_must_be_declared() {
    for (source, library, line, column) in [
        ("(Gtk.Window)", "Gtk", 1, 1),
        ("(using Adw 1)\n(Gtk.Window)", "Gtk", 2, 1),
        ("(template T :extends Gtk.Box)", "Gtk", 1, 1),
        ("; a comment\n  (Gtk.Window)", "Gtk", 2, 3),
        ("(menu :id m (item :label \"x\"))", "Gtk", 1, 1),
        ("(using Gtk 4.0)\n(Adw.Bin)", "Adw", 2, 2),
        (
            "(using Gtk 4.0)\n(Gtk.Box (Adw.Bin) (Adw.Clamp))",
            "Adw",
            2,
            11,
        ),
        (
            "(using Gtk 4.0)\n(template T :extends Adw.Bin)",
            "Adw",
            2,
            22,
        ),
        (
            "(using Gtk 4.0)\n(template Adw.Bin (Adw.Clamp))",
            "Adw",
            2,
            11,
        ),
    ] {
        let errors = analyze_raw(source).unwrap_err();
        assert_eq!(errors.len(), 1, "{source}");
        assert_eq!(
            errors[0].kind,
            ErrorKind::MissingUsing {
                library: library.to_string()
            }
        );
        assert_eq!(location(errors[0].span)[..2], [line, column], "{source}");
    }
    for source in [
        "",
        "; only a comment",
        "(using Adw 1)",
        "(using Adw 1)\n(Gtk.Window)\n(using Gtk 4.0)",
    ] {
        assert!(analyze_raw(source).is_ok(), "{source}");
    }
}

#[test]
fn a_missing_using_next_to_other_errors() {
    let codes = |source| -> Vec<&str> {
        let errors = analyze_raw(source).unwrap_err();
        errors.iter().map(|e| e.kind.code()).collect()
    };
    // a broken `using` is the real problem
    assert_eq!(codes("(using Gtk)\n(Gtk.Window)"), ["malformed-form"]);
    assert_eq!(codes("(Gtk.Box :a)"), ["missing-using", "missing-value"]);
}

// --- Objects and values ----------------------------------------------------

#[test]
fn an_object_with_properties_children_and_relations() {
    let object = object(
        "(Gtk.Box
           :id box
           :orientation vertical
           (Gtk.Label :label \"Hi\")
           :spacing 12
           (:end (Gtk.Button :label \"Go\")))",
    );
    assert_eq!(library_and_name(&object.type_name), (Some("Gtk"), "Box"));
    assert_eq!(object.body.id.as_ref().unwrap().name, "box");
    assert_eq!(
        properties(&object.body),
        [
            "orientation {:kind :symbol, :value vertical}",
            "spacing {:kind :integer, :value 12}"
        ]
    );
    assert_eq!(types(&object.body.children), ["Label"]);
    assert_eq!(object.body.relations[0].name, "end");
    assert_eq!(types(&object.body.relations[0].children), ["Button"]);
}

#[test]
fn every_kind_of_value() {
    let source = "(Gtk.Entry :id e)
        (Gtk.Thing :a \"s\" :b 1 :c 1.5 :d true :f sym :g [x 2]
          :h (_ \"Hi\") :i (_ \"Open\" :context \"menu\" :comments \"A verb\")
          :j (bind e :text) :k (Gtk.Label))";
    let thing = &model(source).objects[1];
    assert_eq!(
        properties(&thing.body)[..9],
        [
            "a {:kind :string, :value \"s\"}",
            "b {:kind :integer, :value 1}",
            "c {:kind :float, :value 1.5}",
            "d {:kind :boolean, :value true}",
            "f {:kind :symbol, :value sym}",
            "g {:kind :vector, :items [{:kind :symbol, :value x} {:kind :integer, :value 2}]}",
            "h {:kind :translatable, :text \"Hi\", :context nil, :comments nil}",
            "i {:kind :translatable, :text \"Open\", :context \"menu\", :comments \"A verb\"}",
            "j {:kind :binding\n :source \"e\"\n :property \"text\"\n \
             :sync-create true\n :inverted false\n :bidirectional false}",
        ]
    );
    let Value::Object(label) = &thing.body.properties[9].value else {
        panic!("not an object")
    };
    assert_eq!(label.type_name.name, "Label");
}

#[test]
fn binding_options() {
    // sync-create, inverted, bidirectional
    for (options, expected) in [
        ("", [true, false, false]),
        (":sync-create true", [true, false, false]),
        (":sync-create false", [false, false, false]),
        (":inverted true", [true, true, false]),
        (":bidirectional true", [true, false, true]),
        (
            ":bidirectional true :inverted true :sync-create false",
            [false, true, true],
        ),
    ] {
        let source = format!("(Gtk.Switch :active (bind a :active {options}))\n(Gtk.Switch :id a)");
        let switch = object(&source);
        let Value::Binding(binding) = &switch.body.properties[0].value else {
            panic!("{source}: not a binding")
        };
        assert_eq!((&*binding.source, &*binding.property), ("a", "active"));
        let flags = [binding.sync_create, binding.inverted, binding.bidirectional];
        assert_eq!(flags, expected, "{source}");
    }
}

#[test]
fn wrong_binding_options() {
    for (options, code) in [
        ("c.d", "unexpected-form"),
        (":inverted", "missing-value"),
        (":inverted 1", "wrong-value-type"),
        (":inverted true :inverted false", "duplicate-option"),
    ] {
        let source = format!("(Gtk.Box :id a :b (bind a :b {options}))");
        assert_eq!(error(&source).kind.code(), code, "{source}");
    }
}

#[test]
fn a_binding_to_a_lookup() {
    let printed = |lookup: &str| {
        let label = object(&format!("(Gtk.Label :id me :label (bind {lookup}))"));
        label.body.properties[0].value.to_edn().to_string()
    };
    let chain = printed("(lookup me :item :as app.Person :address :as Gtk.Address :city)");
    insta::assert_snapshot!(chain);

    // a lookup can start from another one
    let nested =
        printed("(lookup (lookup me :item) :as app.Person :address :as Gtk.Address :city)");
    assert_eq!(chain, nested);
}

#[test]
fn a_binding_reads_one_property() {
    for (binding, code) in [
        ("a.x", "dotted-property"),
        ("a.x :inverted true", "dotted-property"),
        ("a :x :y", "chain-in-binding"),
        ("a :x :as app.T :y", "chain-in-binding"),
        ("a :x :inverted true :y", "chain-in-binding"),
        ("a :x :y 1", "unknown-option"),
    ] {
        let source = format!("(Gtk.Box :id a :b (bind {binding}))");
        assert_eq!(error(&source).kind.code(), code, "{source}");
    }
}

#[test]
fn a_try_with_a_fallback() {
    let label = object(
        "(Gtk.Label :id me :label
           (bind (try (lookup me :title) (lookup me :name) (_ \"Untitled\"))))",
    );
    insta::assert_snapshot!(label.body.properties[0].value.to_edn().to_string());
    model("(Gtk.DropDown :expression (try (lookup this :as app.A :name) 5))");
    model("(Gtk.Label :id a :label (bind (lookup (try (lookup a :x) (lookup a :y)) :z)))");
}

#[test]
fn closures() {
    let label = object(
        "(Gtk.Label :id me :label
           (bind (closure join (lookup me :name) (closure now :returns Gtk.Label) 5 (_ \"x\")
                   :returns string)))",
    );
    insta::assert_snapshot!(label.body.properties[0].value.to_edn().to_string());
    for returns in ["string", "int", "bool", "double", "Gtk.Box", "app.Song"] {
        model(&format!(
            "(Gtk.Label :label (bind (closure f :returns {returns})))"
        ));
    }
    model("(Gtk.DropDown :expression (closure f (lookup this :as app.A :b) :returns string))");
    model("(Gtk.Label :label (bind (try (closure f :returns string) \"x\")))");
}

#[test]
fn wrong_closures() {
    for (form, code) in [
        ("(closure)", "malformed-form"),
        ("(closure \"f\" :returns string)", "malformed-form"),
        ("(closure f)", "missing-return-type"),
        ("(closure f 5)", "missing-return-type"),
        ("(closure f :returns)", "missing-value"),
        ("(closure f :returns \"string\")", "wrong-value-type"),
        ("(closure f :returns String)", "invalid-return-type"),
        ("(closure f :returns Gsk.Path)", "missing-using"),
        ("(closure f :return string)", "unknown-option"),
        ("(closure f a :returns string)", "unexpected-form"),
        ("(closure f :returns string 5)", "unexpected-form"),
        (
            "(closure f (lookup nobody :x) :returns string)",
            "unknown-id",
        ),
        (
            "(closure f :returns bool) :inverted true",
            "options-on-expression",
        ),
    ] {
        let source = format!("(Gtk.Box :id a :b (bind {form}))");
        assert_eq!(error(&source).kind.code(), code, "{source}");
    }
}

#[test]
fn wrong_tries() {
    for (form, code) in [
        ("(try)", "malformed-form"),
        ("(try \"a\")", "malformed-form"),
        ("(try (lookup a :x) a)", "unexpected-form"),
        ("(try (lookup a :x) nil)", "unexpected-form"),
        ("(try (lookup a :x) (Gtk.Label))", "unexpected-form"),
        ("(try (lookup a :x) (_ 1))", "malformed-form"),
        ("(try (lookup nobody :x) \"b\")", "unknown-id"),
        (
            "(try (lookup a :x) \"b\") :inverted true",
            "options-on-expression",
        ),
    ] {
        let source = format!("(Gtk.Box :id a :b (bind {form}))");
        assert_eq!(error(&source).kind.code(), code, "{source}");
    }
}

#[test]
fn a_lookup_as_the_value_of_a_property() {
    let expected = "{:kind :lookup\n :property \"name\"\n :library nil\n :type \"Language\"\n \
                    :source {:kind :this}}";
    let lookup = "(lookup this :as app.Language :name)";
    for source in [
        format!("(Gtk.DropDown :expression {lookup})"),
        format!("(app.Chooser :any-name {lookup})"),
    ] {
        let value = &object(&source).body.properties[0].value;
        assert_eq!(value.to_edn().to_string(), expected, "{source}");
    }
    model(&format!("(template T :any-name {lookup})"));
    model(&format!("(Gtk.Label :label (bind {lookup}))"));

    // broken ones are reported once, and only a value can be an expression
    let broken = error("(Gtk.DropDown :expression (lookup))");
    assert_eq!(broken.kind, ErrorKind::MalformedForm(Form::Lookup));
    let nested = error(&format!("(Gtk.DropDown :expression [{lookup}])"));
    let (found, place) = (Found::List, Place::Vector);
    assert_eq!(nested.kind, ErrorKind::UnexpectedForm { found, place });
}

#[test]
fn wrong_lookups() {
    for (binding, code) in [
        ("(lookup a :x) :inverted true", "options-on-expression"),
        ("(lookup a :x) :inverted", "options-on-expression"),
        ("(lookup a.x :y)", "dotted-property"),
        ("(lookup a :x y)", "unexpected-form"),
        ("(lookup a :x \"y\")", "unexpected-form"),
        ("(lookup this :x)", "untyped-this"),
        ("(lookup this :x :as Gtk.Box :y)", "untyped-this"),
        ("(lookup this :as string :x)", "invalid-type-name"),
        ("this :x", "unknown-id"),
        ("(lookup a :as)", "missing-value"),
        ("(lookup a :as :x)", "missing-value"),
        ("(lookup a :as \"T\" :x)", "wrong-value-type"),
        ("(lookup a :as string :x)", "invalid-type-name"),
        ("(lookup a :as app.A :as app.B :x)", "consecutive-types"),
        ("(lookup a :x :as app.A :as app.B :y)", "consecutive-types"),
        ("(lookup a :x :as app.A)", "type-without-property"),
        ("(lookup a :as Gsk.Path :x)", "missing-using"),
        ("(lookup nobody :x)", "unknown-id"),
        ("(lookup (lookup nobody :x) :y)", "unknown-id"),
    ] {
        let source = format!("(Gtk.Box :id a :b (bind {binding}))");
        assert_eq!(error(&source).kind.code(), code, "{source}");
    }
}

#[test]
fn signals() {
    let source = "(Gtk.Button :id other
           (on clicked any_name_at_all)
           (on notify::label save :after true :swapped false :object other))";
    let button = object(source);
    let printed = printed(&button.body.signals, |s| s.to_edn());
    assert_eq!(
        printed,
        [
            "{:kind :signal, :name \"clicked\", :callback \"any_name_at_all\", :options {}}",
            "{:kind :signal\n :name \"notify::label\"\n :callback \"save\"\n \
             :options {:after true, :swapped false, :object \"other\"}}",
        ]
    );
}

#[test]
fn spans_point_back_at_the_source() {
    let object = object("(Gtk.Box\n  :spacing 12\n  (Gtk.Label))");
    let property = &object.body.properties[0];
    assert_eq!(location(object.span), [1, 1, 3, 15]);
    assert_eq!(location(object.type_name.span), [1, 2, 1, 9]);
    assert_eq!(location(property.span), [2, 3, 2, 14]);
    assert_eq!(location(property.name_span), [2, 3, 2, 11]);
    assert_eq!(location(object.body.children[0].span), [3, 3, 3, 14]);
}

// --- Type names ------------------------------------------------------------

#[test]
fn the_two_spellings_of_a_type_name() {
    let model = model("(Gtk.Box)\n(app.MyWidget)");
    let names: Vec<_> = model
        .objects
        .iter()
        .map(|object| library_and_name(&object.type_name))
        .collect();
    assert_eq!(names, [(Some("Gtk"), "Box"), (None, "MyWidget")]);
}

#[test]
fn app_is_not_a_library() {
    assert_eq!(error("(using app 1)").kind, ErrorKind::ReservedLibrary);
}

#[test]
fn a_type_name_with_another_separator() {
    for (name, expected) in [
        ("Gtk/Box", "Gtk.Box"),
        ("Gtk::Box", "Gtk.Box"),
        ("app/Song", "app.Song"),
    ] {
        let ErrorKind::InvalidTypeName { suggestions, .. } = error(&format!("({name})")).kind
        else {
            panic!("{name}")
        };
        assert_eq!(suggestions, [expected]);
    }
}

#[test]
fn invalid_type_names() {
    for name in [
        "Box",
        "Gtk.",
        ".Box",
        "_Gtk.Box",
        "Gtk.Box.Extra",
        "app.",
        "app.a.b",
        "app.Foo/Bar",
    ] {
        let error = error(&format!("({name})"));
        let name = name.to_string();
        assert_eq!(location(error.span), [1, 2, 1, 2 + name.len()]);
        assert_eq!(
            error.kind,
            ErrorKind::InvalidTypeName {
                name,
                suggestions: vec![],
                guess: None,
            }
        );
    }
    for source in ["(Gtk.Box :child (Label))", "(Gtk.Box (:top (Label)))"] {
        assert_eq!(codes(source), ["invalid-type-name"], "{source}");
    }
}

#[test]
fn a_bad_type_name_does_not_hide_the_problems_inside() {
    for (source, expected) in [
        ("(Box :spacing)", ["invalid-type-name", "missing-value"]),
        ("(Gtk.Box (Label))\n(Box)", ["invalid-type-name"; 2]),
        // names that are not special
        ("(callback f)", ["invalid-type-name", "unexpected-form"]),
        ("(type MyWidget)", ["invalid-type-name", "unexpected-form"]),
        (
            "(section {:a 1})",
            ["invalid-type-name", "map-not-supported"],
        ),
    ] {
        assert_eq!(codes(source), expected, "{source}");
    }
}

/// The form belongs to the type that was meant, so it is not a mistake too.
#[test]
fn forms_inside_a_type_without_its_library() {
    let source = "(SizeGroup (widgets a))\n(StringList (strings \"a\"))";
    assert_eq!(codes(source), ["invalid-type-name"; 2]);
    assert_eq!(
        codes("(SizeGroup (widgets))"),
        ["invalid-type-name"],
        "nothing is known about it"
    );
    assert_eq!(codes("(Box (bind a :b))")[1], "misplaced-form");
}

#[test]
fn libraries_declared_in_a_file_with_errors() {
    let source = "(using Gtk 4.0)\n(Box)\n(using)\n(using Adw 1)";
    let usings = declared_libraries(&read_all(source).unwrap(), source);
    let found: Vec<_> = usings.iter().map(|u| (&*u.library, &*u.version)).collect();
    assert_eq!(found, [("Gtk", "4.0"), ("Adw", "1")]);
}

// --- Templates -------------------------------------------------------------

#[test]
fn a_template() {
    let model = model(
        "(Gtk.Adjustment :id adjustment)
         (template MainWindow
           :extends Adw.ApplicationWindow
           :title \"Hi\"
           :id window
           (Gtk.Label :label (bind template :x))
           (tag condition \"x\"))",
    );
    assert_eq!(types(&model.objects), ["Adjustment"]);
    let template = model.template.unwrap();
    assert_eq!(library_and_name(&template.name), (None, "MainWindow"));
    assert_eq!(
        library_and_name(&template.extends.unwrap()),
        (Some("Adw"), "ApplicationWindow")
    );
    assert_eq!(template.body.id.as_ref().unwrap().name, "window");
    assert_eq!(property_names(&template.body), ["title"]);
    assert_eq!(types(&template.body.children), ["Label"]);
    assert_eq!(template.body.tags[0].name, "condition");
}

#[test]
fn extends_can_only_be_given_once() {
    let error = error("(template T :extends Gtk.Box :extends Gtk.Window)");
    assert_eq!(error.kind.code(), "duplicate-extends");
}

#[test]
fn template_names() {
    for (name, expected) in [
        ("MainWindow", (None, "MainWindow")),
        ("Main-Window_2", (None, "Main-Window_2")),
        ("Gtk.ListItem", (Some("Gtk"), "ListItem")),
    ] {
        let template = template(&format!("(template {name})"));
        assert_eq!(library_and_name(&template.name), expected);
        assert_eq!(template.extends, None);
    }
    for name in ["app.MainWindow", "a/b", "Gtk.", "a.b.c"] {
        let expected = ErrorKind::InvalidTemplateName {
            name: name.to_string(),
        };
        assert_eq!(error(&format!("(template {name})")).kind, expected);
    }
}

#[test]
fn extends_uses_the_spellings_of_existing_types() {
    let parent = template("(template T :extends app.BaseWindow)").extends;
    assert_eq!(library_and_name(&parent.unwrap()), (None, "BaseWindow"));
    check_first(&[(
        "(template T :extends Window)",
        ErrorKind::InvalidTypeName {
            name: "Window".to_string(),
            suggestions: vec![],
            guess: None,
        },
    )]);
}

#[test]
fn a_nested_template_is_a_separate_document() {
    let source = "(Gtk.ListView :id label
        :factory (Gtk.BuilderListItemFactory
                   (template Gtk.ListItem :child (Gtk.Label :id label))))";
    let model = model(source);
    assert_eq!(model.template, None);
    let crate::model::Value::Object(factory) = &model.objects[0].body.properties[0].value else {
        panic!("not an object")
    };
    let template = &factory.body.templates[0];
    assert_eq!(library_and_name(&template.name), (Some("Gtk"), "ListItem"));

    let inner_used_outside = "(Gtk.Box
        (Gtk.BuilderListItemFactory
          (template Gtk.ListItem :child (Gtk.Label :id inner)))
        (Gtk.Label :label (bind inner :text)))";
    let outer_used_inside = "(Gtk.Box :id inner
        (Gtk.BuilderListItemFactory
          (template Gtk.ListItem :child (Gtk.Label :label (bind inner :text)))))";
    for source in [inner_used_outside, outer_used_inside] {
        let expected = ErrorKind::UnknownId {
            name: "inner".to_string(),
            suggestion: None,
        };
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn templates_of_list_items() {
    for name in ["ListItem", "ListHeader", "ColumnViewCell", "ColumnViewRow"] {
        model(&format!(
            "(Gtk.BuilderListItemFactory (template Gtk.{name}))"
        ));
    }
    model(
        "(Gtk.BuilderListItemFactory (template Gtk.ListItem
           :child (Gtk.Label :label (bind (lookup template :item :as app.Song :title)))))",
    );

    let code = |templates: &str| {
        let source = format!("(Gtk.BuilderListItemFactory {templates})");
        error(&source).kind.code()
    };
    let twice = "(template Gtk.ListItem) (template Gtk.ListItem)";
    assert_eq!(code(twice), "multiple-item-templates");
    for name in ["Gtk.Box", "Adw.ListItem", "ListItem", "MyItem"] {
        assert_eq!(code(&format!("(template {name})")), "invalid-item-template");
    }
    assert_eq!(code("(template a/b)"), "invalid-template-name");
}

#[test]
fn a_list_item_has_no_nested_children() {
    for (name, child, has_child) in [
        ("ListItem", "(Gtk.Label)", true),
        ("ListHeader", "(:top (Gtk.Label))", true),
        ("ColumnViewCell", "(Gtk.Label)", true),
        ("ColumnViewRow", "(Gtk.Label)", false),
    ] {
        let source = format!("(Gtk.BuilderListItemFactory (template Gtk.{name} {child}))");
        let expected = ErrorKind::ChildOfItemTemplate { has_child };
        assert_eq!(error(&source).kind, expected, "{source}");
    }
}

#[test]
fn only_one_template_at_the_top_level() {
    let error = error("(template A :extends Gtk.Box)\n(template B :extends Gtk.Box)");
    let ErrorKind::MultipleTemplates { first } = error.kind else {
        panic!("{error:?}")
    };
    assert_eq!((first.start.line, error.span.start.line), (1, 2));
}

// --- Action targets --------------------------------------------------------

#[test]
fn action_targets() {
    for (written, kind) in [
        ("\"light\"", ScalarKind::String("light".to_string())),
        ("5", ScalarKind::Integer(5)),
        ("-2147483648", ScalarKind::Integer(-2147483648)),
        ("1.5", ScalarKind::Float(1.5)),
        ("true", ScalarKind::Boolean(true)),
    ] {
        let button = object(&format!("(Gtk.Button :action-target {written})"));
        let Value::Text(Text::Target(target)) = &button.body.properties[0].value else {
            panic!("{written}: not a target")
        };
        assert_eq!(target.kind, kind);

        let model = model(&format!("(menu :id m (item :target {written}))"));
        let MenuChild::Item(item) = &model.menus[0].children[0] else {
            panic!("not an item")
        };
        let Text::Target(target) = &item.attributes[0].value else {
            panic!("{written}: not a target")
        };
        assert_eq!(target.kind, kind);
    }

    let breakpoint = object("(Adw.Breakpoint (set b :action-target 5))\n(Gtk.Button :id b)");
    let TagContent::Text(Text::Target(_)) = &breakpoint.body.tags[0].content[0] else {
        panic!("not a target")
    };
    // a target can be bound, and `target` means nothing special on an object
    model("(Gtk.Button :id b :action-target (bind b :action-target))");
    model("(app.Thing :target sym)");
}

#[test]
fn numbers_in_expressions_have_32_bits() {
    for form in ["try 1 {}", "closure f {} :returns int"] {
        let source = |number: &str| {
            let form = form.replace("{}", number);
            format!("(Gtk.Box :spacing (bind ({form})))")
        };
        for number in ["2147483647", "-2147483648", "3000000000.0"] {
            model(&source(number));
        }
        for number in ["2147483648", "-2147483649"] {
            assert_eq!(error(&source(number)).kind.code(), "not-int32");
        }
    }
}

#[test]
fn wrong_action_targets() {
    for (target, code) in [
        ("light", "wrong-value-type"),
        ("(_ \"light\")", "wrong-value-type"),
        ("nil", "nil-value"),
        ("[1 2]", "wrong-value-type"),
        ("(Gtk.Box)", "wrong-value-type"),
        ("2147483648", "not-int32"),
    ] {
        for source in [
            format!("(Gtk.Button :action-target {target})"),
            format!("(menu :id m (item :target {target}))"),
            format!("(Adw.Breakpoint (set b :action-target {target}))\n(Gtk.Button :id b)"),
        ] {
            assert_eq!(error(&source).kind.code(), code, "{source}");
        }
    }
}

// --- Tags ------------------------------------------------------------------

#[test]
fn a_tag_mirrors_an_xml_element() {
    let content = "\"s\" 1 1.5 true sym (_ \"Hi\") (tag inner \"deep\" :name n)";
    let source = format!("(Gtk.Box (tag marks) (tag x :object nobody {content}))");
    let printed = printed(&object(&source).body.tags, |tag| tag.to_edn());
    assert_eq!(
        printed[0],
        "{:kind :tag, :name \"marks\", :attributes [], :content []}"
    );
    insta::assert_snapshot!(printed[1]);
}

#[test]
fn attributes_and_content_may_come_in_any_order() {
    let tag = |source| printed(&object(source).body.tags, |tag| tag.to_edn());
    let expected = tag("(Gtk.Box (tag setter :object a :property p value))");
    for source in [
        "(Gtk.Box (tag setter value :object a :property p))",
        "(Gtk.Box (tag setter :object a value :property p))",
    ] {
        assert_eq!(tag(source), expected);
    }
}

#[test]
fn invalid_tag_names() {
    for name in ["a/b", "a.b", "1a", "app/x", "a:b"] {
        let error = error(&format!("(Gtk.Box (tag {name}))"));
        let name = name.to_string();
        assert_eq!(error.kind, ErrorKind::InvalidTagName { name });
    }
}

#[test]
fn attribute_values_must_be_simple() {
    for (value, found) in [
        ("[1]", Found::Vector),
        ("(Gtk.Label)", Found::List),
        ("(_ \"x\")", Found::List),
    ] {
        let expected = ErrorKind::WrongValueType {
            keyword: "a".to_string(),
            expected: Expected::Scalar,
            found,
        };
        assert_eq!(
            error(&format!("(Gtk.Box (tag x :a {value}))")).kind,
            expected
        );
    }
}

// --- Structure errors ------------------------------------------------------

#[test]
fn unexpected_forms() {
    for (source, found, place) in [
        ("42", Found::Integer, Place::TopLevel),
        ("\"text\"", Found::String, Place::TopLevel),
        ("[a]", Found::Vector, Place::TopLevel),
        ("{:a 1}", Found::Map, Place::TopLevel),
        (":keyword", Found::Keyword, Place::TopLevel),
        ("sym", Found::Symbol, Place::TopLevel),
        ("(:top (Gtk.Box))", Found::Relation, Place::TopLevel),
        ("(Gtk.Box \"text\")", Found::String, Place::Object),
        ("(Gtk.Box 1)", Found::Integer, Place::Object),
        ("(Gtk.Box (:top \"x\"))", Found::String, Place::Relation),
        ("(Gtk.Box (:top ()))", Found::List, Place::Relation),
        ("(Gtk.Box (tag x [a]))", Found::Vector, Place::Tag),
        ("(Gtk.Box (tag x (Gtk.Label)))", Found::List, Place::Tag),
        ("(Gtk.Box (tag x nil))", Found::Nil, Place::Tag),
        ("(Gtk.Box :b [:c])", Found::Keyword, Place::Vector),
        ("(Gtk.Box :b (:c))", Found::Relation, Place::Value),
        (
            "(Gtk.Box (on a f 1))",
            Found::Integer,
            Place::Options(Form::On),
        ),
        (
            "(Gtk.Box (margins 12))",
            Found::Integer,
            Place::Options(Form::Margins),
        ),
    ] {
        let expected = ErrorKind::UnexpectedForm { found, place };
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn invalid_lists() {
    let head = |found| ErrorKind::InvalidListHead { found };
    check_first(&[
        ("()", ErrorKind::EmptyList),
        ("(Gtk.Box ())", ErrorKind::EmptyList),
        ("(Gtk.Box :a ())", ErrorKind::EmptyList),
        ("(\"a\")", head(Found::String)),
        ("(1 2)", head(Found::Integer)),
        ("(Gtk.Box ([]))", head(Found::Vector)),
    ]);
}

#[test]
fn forms_in_the_wrong_place() {
    for (source, form) in [
        ("(using Gtk 4.0)\n(Gtk.Box (using Adw 1))", Form::Using),
        ("(on clicked f)", Form::On),
        ("(Gtk.Box (:top (on clicked f)))", Form::On),
        ("(Gtk.Box (tag x (on clicked f)))", Form::On),
        ("(tag x)", Form::Tag),
        ("(Gtk.Box (:top (tag x)))", Form::Tag),
        ("(_ \"x\")", Form::Translate),
        ("(Gtk.Box (_ \"x\"))", Form::Translate),
        ("(bind a :b)", Form::Bind),
        ("(Gtk.Box (bind a :b))", Form::Bind),
        ("(Gtk.Box (tag x (bind a :b)))", Form::Bind),
        ("(lookup b :a)", Form::Lookup),
        ("(Gtk.Box (lookup b :a))", Form::Lookup),
        ("(Gtk.Box :a (lookup b :a))", Form::Lookup),
        ("(try 1 2)", Form::Try),
        ("(Gtk.Box (try 1 2))", Form::Try),
        ("(Gtk.Box :a (try 1 2))", Form::Try),
        ("(closure f :returns int)", Form::Closure),
        ("(Gtk.Box (closure f :returns int))", Form::Closure),
        ("(Gtk.Box :a (closure f :returns int))", Form::Closure),
        ("(Gtk.Box :a (template T))", Form::Template),
        ("(Gtk.Box (template T))", Form::Template),
        ("(template T (template Gtk.ListItem))", Form::Template),
        ("(margins :all 1)", Form::Margins),
        ("(Gtk.Box (:top (margins :all 1)))", Form::Margins),
        ("(layout :a 1)", Form::Layout),
        ("(Gtk.Box (:top (layout :a 1)))", Form::Layout),
        ("(Gtk.Box (tag x (layout :a 1)))", Form::Layout),
        ("(accessibility :label 1)", Form::Accessibility),
        (
            "(Gtk.Box (tag x (accessibility :label 1)))",
            Form::Accessibility,
        ),
        ("(response a \"A\")", Form::Response),
        ("(Gtk.Box (response a \"A\"))", Form::Response),
        ("(Adw.Dialog (response a \"A\"))", Form::Response),
        (
            "(Gtk.Box (translation-domain \"a\"))",
            Form::TranslationDomain,
        ),
        (
            "(Gtk.Box :a (translation-domain \"a\"))",
            Form::TranslationDomain,
        ),
        ("(condition :max-width 1)", Form::Condition),
        ("(Gtk.Box (condition :max-width 1))", Form::Condition),
        ("(Adw.Breakpoint (and :max-width 1))", Form::And),
        ("(Gtk.Box :a (or :max-width 1))", Form::Or),
        (
            "(Adw.Breakpoint (condition (condition :max-width 1)))",
            Form::Condition,
        ),
        ("(strings \"a\")", Form::Strings),
        ("(Gtk.Box (strings \"a\"))", Form::Strings),
        ("(widgets a)", Form::Widgets),
        ("(Gtk.Box (widgets a))", Form::Widgets),
        ("(app.SizeGroup (widgets a))", Form::Widgets),
        ("(Gtk.SizeGroup (strings \"a\"))", Form::Strings),
        ("(offsets :a 1)", Form::Offsets),
        ("(Gtk.Box (offsets :a 1))", Form::Offsets),
        ("(mark 1)", Form::Mark),
        ("(Gtk.Box (mark 1))", Form::Mark),
        ("(styles \"a\")", Form::Styles),
        ("(Gtk.Box (tag x (styles \"a\")))", Form::Styles),
        ("(set a :b 1)", Form::Set),
        ("(unset a :b)", Form::Unset),
        ("(Gtk.Box (unset a :b))", Form::Unset),
        ("(Gtk.Box (set a :b 1))", Form::Set),
        ("(template T (set a :b 1))", Form::Set),
        ("(app.Breakpoint (set a :b 1))", Form::Set),
        ("(Gtk.Box (menu :id m))", Form::Menu),
        ("(Gtk.Box (:top (menu :id m)))", Form::Menu),
        ("(Gtk.Box (tag x (menu :id m)))", Form::Menu),
    ] {
        let expected = ErrorKind::MisplacedForm(form);
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

/// The value that should be there is probably missing.
#[test]
fn a_form_where_a_value_should_be() {
    for (source, form) in [
        ("(Gtk.Box :a (on clicked f))", Form::On),
        ("(Gtk.Box :a (tag x))", Form::Tag),
        ("(Gtk.Box :a (margins :all 1))", Form::Margins),
        ("(Gtk.Box :a (layout :a 1))", Form::Layout),
        ("(Gtk.Box :a (accessibility :label 1))", Form::Accessibility),
        ("(Gtk.Box :a (strings \"a\"))", Form::Strings),
        ("(Gtk.SizeGroup :a (widgets a))", Form::Widgets),
        ("(Gtk.Box :a (offsets :a 1))", Form::Offsets),
        ("(Gtk.Box :a (mark 1))", Form::Mark),
        ("(Gtk.Box :a (unset a :b))", Form::Unset),
        ("(Gtk.Box :a (set a :b 1))", Form::Set),
    ] {
        let error = error(source);
        let ErrorKind::FormAsValue {
            form: found,
            keyword,
            key,
        } = error.kind
        else {
            panic!("{source}: {error:?}")
        };
        assert_eq!((found, keyword.as_str()), (form, "a"), "{source}");
        assert_eq!(key.text(source), ":a");
    }
}

/// The contents belong to the form that was meant, so there is one error.
#[test]
fn misspelt_forms() {
    for (source, name, suggestion) in [
        (
            "(Gtk.StringList (string \"this\" \"and\" \"that\"))",
            "string",
            "strings",
        ),
        ("(Gtk.Box (sett a))", "sett", "set"),
        ("(Gtk.Box (:top (style \"a\")))", "style", "styles"),
        ("(Gtk.Label :label (bnd a :b))", "bnd", "bind"),
        ("(Gtk.Label :label (bind (lokup a :b)))", "lokup", "lookup"),
        (
            "(Gtk.Label :label (bind (try (lokup a :b) 1)))",
            "lokup",
            "lookup",
        ),
        ("(Gtk.DropDown :expression (lokup a :b))", "lokup", "lookup"),
        ("(menu :id m (itm :label \"a\"))", "itm", "item"),
        (
            "(menu :id m (section (submeun :label \"a\")))",
            "submeun",
            "submenu",
        ),
        (
            "(Adw.Breakpoint (condition (adn :max-width 1 :max-height 2)))",
            "adn",
            "and",
        ),
        ("(Gtk.Box (tag x (tga y)))", "tga", "tag"),
        ("(templat T :extends Gtk.Box)", "templat", "template"),
        ("(usng Gio 2.0)\n(Gio.ListStore)", "usng", "using"),
    ] {
        let error = error(source);
        assert_eq!(error.span.text(source), name);
        let name = name.to_string();
        assert_eq!(error.kind, ErrorKind::UnknownForm { name, suggestion });
    }
    // these are meant to be types
    for source in ["(Menu)", "(Foo.menus)", "(Foo/menu)"] {
        assert_ne!(codes(source), ["unknown-form"], "{source}");
    }
}

#[test]
fn malformed_forms() {
    for (source, form) in [
        ("(Gtk.Box (on clicked))", Form::On),
        ("(Gtk.Box (on \"x\" f))", Form::On),
        ("(Gtk.Box (on clicked \"f\"))", Form::On),
        ("(Gtk.Box (tag))", Form::Tag),
        ("(Gtk.Box (tag \"x\"))", Form::Tag),
        ("(Gtk.Box (tag :a 1))", Form::Tag),
        ("(Gtk.Box :b (bind x))", Form::Bind),
        ("(Gtk.Box :b (bind x y))", Form::Bind),
        ("(Gtk.Box :b (bind x.))", Form::Bind),
        ("(Gtk.Box :b (bind .x))", Form::Bind),
        ("(Gtk.Box :id a :b (bind a.b.c))", Form::Bind),
        ("(Gtk.Box :b (bind))", Form::Bind),
        ("(Gtk.Box :b (bind :inverted true))", Form::Bind),
        ("(Gtk.Box :b (bind \"a.b\"))", Form::Bind),
        ("(Gtk.Box :b (bind (lookup)))", Form::Lookup),
        ("(Gtk.Box :id a :b (bind (lookup a)))", Form::Lookup),
        ("(Gtk.Box :b (bind (lookup :x a)))", Form::Lookup),
        ("(Gtk.Box :b (bind (lookup \"a\" :x)))", Form::Lookup),
        ("(Gtk.Box :b (bind (lookup (_ \"a\") :x)))", Form::Lookup),
        ("(Gtk.Box :b (_ 1))", Form::Translate),
        ("(Gtk.Box :b (_))", Form::Translate),
        ("(Adw.Breakpoint (set))", Form::Set),
        ("(Adw.Breakpoint (unset))", Form::Unset),
        ("(Adw.Breakpoint (unset a))", Form::Unset),
        ("(Adw.Breakpoint (unset :a))", Form::Unset),
        ("(Adw.Breakpoint (set a))", Form::Set),
        ("(Adw.Breakpoint (set \"a\" :b 1))", Form::Set),
        ("(Adw.Breakpoint (set :b 1))", Form::Set),
        ("(template)", Form::Template),
        ("(template \"T\")", Form::Template),
        ("(Gtk.Box (margins))", Form::Margins),
        ("(Gtk.Box (layout))", Form::Layout),
        ("(Gtk.Box (accessibility))", Form::Accessibility),
        ("(Adw.AlertDialog (response))", Form::Response),
        ("(Adw.AlertDialog (response a))", Form::Response),
        ("(Adw.AlertDialog (response :a \"A\"))", Form::Response),
        ("(Adw.AlertDialog (response \"a\" \"A\"))", Form::Response),
        ("(Adw.AlertDialog (response a b))", Form::Response),
        (
            "(Adw.AlertDialog (response a :enabled true))",
            Form::Response,
        ),
        ("(Adw.AlertDialog (response a (_ 1)))", Form::Translate),
        ("(translation-domain)", Form::TranslationDomain),
        ("(translation-domain \"\")", Form::TranslationDomain),
        ("(translation-domain app)", Form::TranslationDomain),
        ("(translation-domain \"a\" \"b\")", Form::TranslationDomain),
        ("(Adw.Breakpoint (condition))", Form::Condition),
        ("(Adw.Breakpoint (condition (and)))", Form::And),
        ("(Adw.Breakpoint (condition (or :max-width 1)))", Form::Or),
        ("(Gtk.StringList (strings))", Form::Strings),
        ("(Gtk.StringList (strings (_ 1)))", Form::Translate),
        ("(Gtk.SizeGroup (widgets))", Form::Widgets),
        ("(Gtk.LevelBar (offsets))", Form::Offsets),
        ("(Gtk.Scale (mark))", Form::Mark),
        ("(Gtk.Scale (mark \"a\"))", Form::Mark),
        ("(Gtk.Scale (mark :position top))", Form::Mark),
        ("(Gtk.Scale (mark 1 (_ 1)))", Form::Translate),
        ("(Gtk.Label (styles))", Form::Styles),
    ] {
        let expected = ErrorKind::MalformedForm(form);
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn a_keyword_without_a_value() {
    for (source, keyword) in [
        ("(Gtk.Box :spacing)", "spacing"),
        ("(Gtk.Box :b :c 1)", "b"),
        ("(Gtk.Box (tag x :b))", "b"),
        ("(Gtk.Box :id)", "id"),
        ("(Gtk.Box :id :b 1)", "id"),
        ("(Gtk.Box (margins :all))", "all"),
        ("(Gtk.Box (layout :column))", "column"),
        ("(Gtk.Box (accessibility :label))", "label"),
        ("(Gtk.Box (accessibility :labelled-by))", "labelled-by"),
        ("(menu :id)", "id"),
        ("(menu :id m (item :label))", "label"),
        ("(menu :id m (section :label))", "label"),
        ("(menu :id m (submenu :label :icon \"x\"))", "label"),
    ] {
        let error = error(source);
        let ErrorKind::MissingValue { keyword: found, .. } = error.kind else {
            panic!("{source}: {error:?}")
        };
        assert_eq!(found, keyword, "{source}");
    }
}

#[test]
fn a_missing_value_says_what_is_needed() {
    for (source, needed) in [
        ("(Gtk.Box :as)", None),
        ("(Gtk.Box :id)", Some(Expected::Symbol)),
        ("(Gtk.Box (margins :all))", Some(Expected::Integer)),
        ("(template T :extends)", Some(Expected::Type)),
        (
            "(Gtk.Box :a (bind (lookup this :as)))",
            Some(Expected::Type),
        ),
        (
            "(Gtk.Box :a (bind (closure f :returns)))",
            Some(Expected::Type),
        ),
    ] {
        let error = error(source);
        let ErrorKind::MissingValue { expected, .. } = error.kind else {
            panic!("{source}: {error:?}")
        };
        assert_eq!(expected, needed, "{source}");
    }
}

#[test]
fn values_of_the_wrong_type() {
    for (source, keyword, expected, found) in [
        (
            "(Gtk.Label :id \"x\")",
            "id",
            Expected::Symbol,
            Found::String,
        ),
        (
            "(template T :extends \"Gtk.Box\")",
            "extends",
            Expected::Type,
            Found::String,
        ),
        (
            "(Gtk.Button (on clicked f :after 1))",
            "after",
            Expected::Boolean,
            Found::Integer,
        ),
        (
            "(Gtk.Label :label (_ \"x\" :context 1))",
            "context",
            Expected::String,
            Found::Integer,
        ),
        (
            "(Gtk.Box (margins :all \"12\"))",
            "all",
            Expected::Integer,
            Found::String,
        ),
        (
            "(Gtk.Box (margins :all 1.5))",
            "all",
            Expected::Integer,
            Found::Float,
        ),
    ] {
        let expected = ErrorKind::WrongValueType {
            keyword: keyword.to_string(),
            expected,
            found,
        };
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn unknown_options() {
    for (source, form, option, allowed, suggestion) in [
        (
            "(Gtk.Button (on clicked f :afte true))",
            Form::On,
            "afte",
            vec!["after", "object", "swapped"],
            Some("after"),
        ),
        (
            "(Gtk.Label :label (_ \"x\" :contex \"m\"))",
            Form::Translate,
            "contex",
            vec!["comments", "context"],
            Some("context"),
        ),
        (
            "(Gtk.Box :b (bind a :b :invert true))",
            Form::Bind,
            "invert",
            vec!["bidirectional", "inverted", "sync-create"],
            Some("inverted"),
        ),
        (
            "(Gtk.Box (margins :tp 1))",
            Form::Margins,
            "tp",
            vec!["all", "block", "bottom", "end", "inline", "start", "top"],
            Some("top"),
        ),
    ] {
        let expected = ErrorKind::UnknownOption {
            form,
            option: option.to_string(),
            allowed,
            suggestion,
        };
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn maps_are_not_supported_yet() {
    for source in [
        "(Gtk.Box :b {:c 1})",
        "(Gtk.Box {:c 1})",
        "(Gtk.Box :b [{:c 1}])",
        "(Gtk.Box (tag x {:a 1}))",
    ] {
        assert_eq!(error(source).kind, ErrorKind::MapNotSupported, "{source}");
    }
}

// --- Duplicates and ids ----------------------------------------------------

#[test]
fn the_same_id_twice() {
    for source in [
        "(Gtk.Label :id a)\n(Gtk.Label :id a)",
        "(menu :id a)\n(Gtk.Box :id a)",
        "(menu :id a)\n(menu :id a)",
        "(menu :id a)\n(Gtk.MenuButton :menu-model (menu :id a))",
    ] {
        let error = error(source);
        let ErrorKind::DuplicateId { id, first } = error.kind else {
            panic!("{error:?}")
        };
        assert_eq!(id, "a");
        assert_eq!((first.start.line, error.span.start.line), (1, 2));
    }
}

#[test]
fn template_and_this_cannot_be_ids() {
    for name in ["template", "this"] {
        let error = error(&format!("(Gtk.Box (Gtk.Label :id {name}))"));
        let expected = ErrorKind::ReservedId {
            name: name.to_string(),
        };
        assert_eq!(error.kind, expected);
        assert_eq!(error.span.start.column, 25);
        assert_eq!(codes(&format!("(menu :id {name})")), ["reserved-id"]);
        model(&format!("(Gtk.Label :id my-{name})"));
    }
}

#[test]
fn the_same_property_twice() {
    for (source, name, from, first_from) in [
        ("(Gtk.Box :spacing 1\n :spacing 2)", "spacing", None, None),
        ("(Gtk.Label :id a\n :id b)", "id", None, None),
        ("(menu :id a\n :id b)", "id", None, None),
        (
            "(Gtk.Box :margin-top 4\n (margins :all 12))",
            "margin-top",
            Some(Form::Margins),
            None,
        ),
        (
            "(Gtk.Box (margins :all 12)\n :margin-top 4)",
            "margin-top",
            None,
            Some(Form::Margins),
        ),
        (
            "(Gtk.Box (margins :top 1)\n (margins :all 2))",
            "margin-top",
            Some(Form::Margins),
            Some(Form::Margins),
        ),
    ] {
        let error = error(source);
        let ErrorKind::DuplicateProperty { first, .. } = error.kind else {
            panic!("{source}: {error:?}")
        };
        let expected = ErrorKind::DuplicateProperty {
            name: name.to_string(),
            first,
            from,
            first_from,
        };
        assert_eq!(error.kind, expected, "{source}");
        assert_eq!((first.start.line, error.span.start.line), (1, 2));
    }
}

#[test]
fn the_same_attribute_or_option_twice() {
    for (source, expected_owner) in [
        ("(Gtk.Box (tag x :a 1 :a 2))", AttributeOwner::Tag),
        (
            "(Gtk.Box (layout :a 1 :a 2))",
            AttributeOwner::Form(Form::Layout),
        ),
        (
            "(Gtk.LevelBar (offsets :a 1 :a 2))",
            AttributeOwner::Form(Form::Offsets),
        ),
        ("(menu :id m (item :a 1 :a 2))", AttributeOwner::MenuItem),
        ("(menu :id m (section :a 1 :a 2))", AttributeOwner::Section),
        ("(menu :id m (submenu :a 1 :a 2))", AttributeOwner::Submenu),
        (
            "(Adw.Breakpoint :id b (set b :a 1 :a 2))",
            AttributeOwner::Form(Form::Set),
        ),
    ] {
        let error = error(source);
        let ErrorKind::DuplicateAttribute { name, owner, first } = error.kind else {
            panic!("{source}: {error:?}")
        };
        assert_eq!((name.as_str(), owner), ("a", expected_owner));
        assert!(first.start.offset < error.span.start.offset);
    }
    let error = error("(Gtk.Box (margins :all 1 :all 2))");
    let ErrorKind::DuplicateOption { form, name, first } = error.kind else {
        panic!("{error:?}")
    };
    assert_eq!((form, name.as_str()), (Form::Margins, ":all"));
    assert!(first.start.offset < error.span.start.offset);
}

#[test]
fn a_translation_domain() {
    let domain = |source| model(source).translation_domain.map(|domain| domain.name);
    assert_eq!(domain("(Gtk.Box)"), None);
    for source in [
        "(translation-domain \"org.a.B\") (Gtk.Box)",
        "(Gtk.Box) (translation-domain \"org.a.B\")",
    ] {
        assert_eq!(domain(source).as_deref(), Some("org.a.B"), "{source}");
    }
    let error = error("(translation-domain \"a\") (translation-domain \"a\")");
    assert_eq!(error.kind.code(), "multiple-translation-domains");
    assert_eq!(location(error.span), [1, 26, 1, 50]);
}

#[test]
fn unknown_ids() {
    for (source, name, suggestion) in [
        (
            "(Gtk.Label :label (bind layuot :text))\n(Gtk.Box :id layout)",
            "layuot",
            Some("layout"),
        ),
        ("(Gtk.Box (on a f :object nobody))", "nobody", None),
        ("(Gtk.Label :label (bind template :x))", "template", None),
        (
            "(template T (Gtk.L :label (bind templat :x)))",
            "templat",
            Some("template"),
        ),
        (
            "(Gtk.Box :id box)\n(Adw.Breakpoint (set bax :a 1))",
            "bax",
            Some("box"),
        ),
        (
            "(Gtk.Box :id box)\n(Gtk.SizeGroup (widgets box bax))",
            "bax",
            Some("box"),
        ),
    ] {
        let expected = ErrorKind::UnknownId {
            name: name.to_string(),
            suggestion: suggestion.map(str::to_string),
        };
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn an_id_may_be_used_before_it_is_defined() {
    model("(Gtk.Box (Gtk.Label :label (bind later :text)) (Gtk.Entry :id later))");
    model("(Adw.Breakpoint (set later :x 1))\n(Gtk.Box :id later)");
    model("(Gtk.SizeGroup (widgets later))\n(Gtk.Box :id later)");
}

// --- Shorthand -------------------------------------------------------------

#[test]
fn margins() {
    for (options, expected) in [
        (":all 12", [Some(12), Some(12), Some(12), Some(12)]),
        (":inline 8 :block 4", [Some(4), Some(4), Some(8), Some(8)]),
        (":end 4 :top 1", [Some(1), None, None, Some(4)]),
        (
            ":top 1 :bottom 2 :start 3 :end 4",
            [Some(1), Some(2), Some(3), Some(4)],
        ),
        // the more specific option wins, whatever the order
        (":all 12 :top 24", [Some(24), Some(12), Some(12), Some(12)]),
        (":top 24 :all 12", [Some(24), Some(12), Some(12), Some(12)]),
        (
            ":all 1 :inline 2 :start 3",
            [Some(1), Some(1), Some(3), Some(2)],
        ),
    ] {
        let object = object(&format!("(Gtk.Box (margins {options}))"));
        let names = ["margin-top", "margin-bottom", "margin-start", "margin-end"];
        let expected: Vec<String> = names
            .iter()
            .zip(expected)
            .filter_map(|(name, value)| {
                Some(format!("{name} {{:kind :integer, :value {}}}", value?))
            })
            .collect();
        assert_eq!(properties(&object.body), expected, "{options}");
    }
}

#[test]
fn margins_sit_among_the_other_properties() {
    let object = object("(Gtk.Box :a 3 (margins :top 1) (Gtk.Label) :b true)");
    assert_eq!(property_names(&object.body), ["a", "margin-top", "b"]);
    let template = template("(template T :extends Gtk.Box (margins :all 1))");
    assert_eq!(template.body.properties.len(), 4);
}

#[test]
fn a_margin_points_at_the_option_that_set_it() {
    let object = object("(Gtk.Box (margins :all 12 :top 24))");
    let [top, bottom, ..] = &object.body.properties[..] else {
        panic!("no margins")
    };
    assert_eq!(location(top.span), [1, 27, 1, 34]);
    assert_eq!(location(bottom.span), [1, 19, 1, 26]);
    assert_eq!(top.from, Some(Form::Margins));
}

#[test]
fn layout_becomes_a_layout_tag() {
    let button = object("(Gtk.Button (layout :column 1 :measure true :transform \"none\"))");
    assert!(button.body.properties.is_empty());
    insta::assert_snapshot!(button.body.tags[0].to_edn().to_string());

    // the root of a template is a widget with a parent too
    model("(template T (layout :column 1))");
}

#[test]
fn layout_errors() {
    for (form, code, start, end) in [
        ("(layout 1)", "unexpected-form", 21, 22),
        ("(layout :a [x])", "wrong-value-type", 24, 27),
        ("(layout :a (bind b :c))", "wrong-value-type", 24, 35),
    ] {
        let source = format!("(Gtk.Button {form})");
        let error = error(&source);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
}

#[test]
fn accessibility_is_sorted_into_groups() {
    let source = "(Gtk.Button :id me
        (accessibility :label (_ \"Download\") :labelled-by me :row-index 2 :checked mixed))";
    insta::assert_snapshot!(object(source).body.tags[0].to_edn().to_string());
    model("(template T (accessibility :labelled-by title) (Gtk.Label :id title))");
}

#[test]
fn accessibility_errors() {
    for (options, code, start, end) in [
        ("1", "unexpected-form", 28, 29),
        (":lable \"x\"", "unknown-accessibility-name", 28, 34),
        // one mistake, not two
        (":nothing", "unknown-accessibility-name", 28, 36),
        (":label [x]", "wrong-value-type", 35, 38),
        (":owns \"a\"", "wrong-value-type", 34, 37),
        (":owns [a a]", "list-in-relation", 34, 39),
        (":owns nobody", "unknown-id", 34, 40),
        (":level 1 :level 2", "duplicate-attribute", 37, 43),
    ] {
        let source = format!("(Gtk.Button (accessibility {options}))\n(Gtk.Box :id a)");
        let error = error(&source);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
    let expected = ErrorKind::UnknownAccessibilityName {
        name: "labeled-by".to_string(),
        suggestion: Some("labelled-by".to_string()),
    };
    let source = "(Gtk.Box (accessibility :labeled-by a))";
    assert_eq!(error(source).kind, expected);
}

#[test]
fn strings_become_an_items_tag() {
    let list = object("(Gtk.StringList (strings \"Violin\" (_ \"Harp\" :context \"music\")))");
    insta::assert_snapshot!(list.body.tags[0].to_edn().to_string());

    let errors = errors("(Gtk.StringList (strings \"a\" b 1 [\"c\"]))");
    let kinds: Vec<_> = errors.iter().map(|e| e.kind.clone()).collect();
    let place = Place::Strings;
    let expected = [Found::Symbol, Found::Integer, Found::Vector]
        .map(|found| ErrorKind::UnexpectedForm { found, place });
    assert_eq!(kinds, expected);
}

#[test]
fn a_vector_only_holds_plain_values() {
    let place = Place::Vector;
    for (item, found) in [
        ("(Gtk.Label)", Found::List),
        ("(bind a :b)", Found::List),
        ("(menu)", Found::List),
        ("()", Found::List),
        ("[\"a\"]", Found::Vector),
        (":a", Found::Keyword),
    ] {
        let source = format!("(Gtk.Box :a [\"x\" {item} 1])");
        assert_eq!(
            error(&source).kind,
            ErrorKind::UnexpectedForm { found, place },
            "{source}"
        );
    }
}

#[test]
fn a_translation_in_a_vector() {
    for source in [
        "(Gtk.StringList :strings [\"Violin\" (_ \"Harp\")])",
        "(Gtk.Label :css-classes [(_ \"title-1\")])",
    ] {
        assert_eq!(
            error(source).kind,
            ErrorKind::TranslationInVector,
            "{source}"
        );
    }
    assert_eq!(
        codes("(Gtk.StringList :strings [(_ \"a\") \"b\" (_ \"c\")])"),
        ["translation-in-vector"; 2]
    );
    object("(Gtk.StringList :strings [\"Violin\" \"Harp\"])");
}

#[test]
fn offsets_become_an_offsets_tag() {
    let bar = object("(Gtk.LevelBar (offsets :low 0 :almost-full 0.9))");
    insta::assert_snapshot!(bar.body.tags[0].to_edn().to_string());
    model("(template T :extends Gtk.LevelBar (offsets :low 0.3))");
}

#[test]
fn offsets_errors() {
    for (offsets, code, start, end) in [
        ("1", "unexpected-form", 24, 25),
        ("\"low\" 0.3", "unexpected-form", 24, 29),
        (":low", "missing-value", 24, 28),
        (":low nil", "nil-value", 29, 32),
        (":low \"1\"", "wrong-value-type", 29, 32),
        (":low -1", "wrong-value-type", 29, 31),
        (":low -0.5", "wrong-value-type", 29, 33),
    ] {
        let source = format!("(Gtk.LevelBar (offsets {offsets}))");
        let error = errors(&source).remove(0);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
}

#[test]
fn widgets_become_a_widgets_tag() {
    let source = "(Gtk.SizeGroup (widgets a b))\n(Gtk.Box :id a)\n(Gtk.Box :id b)";
    let group = &model(source).objects[0];
    insta::assert_snapshot!(group.body.tags[0].to_edn().to_string());

    let errors = errors("(Gtk.SizeGroup (widgets a \"b\" 1 [c]))\n(Gtk.Box :id a)");
    let kinds: Vec<_> = errors.iter().map(|e| e.kind.clone()).collect();
    let place = Place::Widgets;
    let expected = [Found::String, Found::Integer, Found::Vector]
        .map(|found| ErrorKind::UnexpectedForm { found, place });
    assert_eq!(kinds, expected);
}

#[test]
fn the_same_widget_twice() {
    let error = error("(Gtk.SizeGroup (widgets a b a))\n(Gtk.Box :id a)\n(Gtk.Box :id b)");
    assert_eq!(error.kind.code(), "duplicate-widget");
    assert_eq!(location(error.span), [1, 29, 1, 30]);
    // a widget can be in several groups
    model("(Gtk.SizeGroup (widgets a))\n(Gtk.SizeGroup (widgets a))\n(Gtk.Box :id a)");
}

#[test]
fn widgets_inside_each_other() {
    let button = "(Gtk.Button :id b)";
    for widget in [
        format!("(Gtk.Box :id a {button})"),
        format!("(Gtk.Box :id a (Gtk.Box {button}))"),
        format!("(Gtk.CenterBox :id a (:start {button}))"),
        format!("(Gtk.Frame :id a :child {button})"),
        format!("(Gtk.Popover :id a {button})"),
        format!("(Gtk.ScrolledWindow (Gtk.Box :id a {button}))"),
    ] {
        let source = format!("(Gtk.SizeGroup (widgets b a))\n{widget}");
        let error = error(&source);
        let (inner, outer) = ("b".to_string(), "a".to_string());
        let expected = ErrorKind::NestedWidgets { inner, outer };
        assert_eq!(error.kind, expected, "{source}");
        assert_eq!(location(error.span), [1, 25, 1, 26], "{source}");
    }
    let in_template = error(
        "(template T :extends Gtk.Box (Gtk.Box :id b))\n(Gtk.SizeGroup (widgets template b))",
    );
    let (inner, outer) = ("b".to_string(), "template".to_string());
    assert_eq!(in_template.kind, ErrorKind::NestedWidgets { inner, outer });
    // the closest one is named
    let deep =
        errors("(Gtk.SizeGroup (widgets a b c))\n(Gtk.Box :id a (Gtk.Box :id b (Gtk.Box :id c)))");
    let names: Vec<_> = deep
        .iter()
        .map(|error| match &error.kind {
            ErrorKind::NestedWidgets { inner, outer } => (inner.as_str(), outer.as_str()),
            kind => panic!("unexpected {kind:?}"),
        })
        .collect();
    assert_eq!(names, [("b", "a"), ("c", "b")]);
    // several forms are still one group, and a list item has its own ids
    for source in [
        "(Gtk.SizeGroup (widgets a) (widgets b))\n(Gtk.Box :id a (Gtk.Box :id b))",
        "(template T :extends Gtk.SizeGroup (widgets a b))\n(Gtk.Box :id a (Gtk.Box :id b))",
        "(Gtk.BuilderListItemFactory (template Gtk.ListItem
           :child (Gtk.Box :id a (Gtk.Box :id b))
           :group (Gtk.SizeGroup (widgets a b))))",
    ] {
        assert_eq!(codes(source), ["nested-widgets"], "{source}");
    }
}

#[test]
fn widgets_gtk_measures_apart() {
    let button = "(Gtk.Button :id b)";
    for widget in [
        format!("(Gtk.Box (Gtk.Box :id a) {button})"),
        format!("(Gtk.MenuButton :id a :popover (Gtk.Popover {button}))"),
        format!("(Gtk.MenuButton :id a :popover (app.Popover {button}))"),
        format!("(Gtk.Box :id a (Gtk.PopoverMenu {button}))"),
        format!("(Gtk.ScrolledWindow :id a {button})"),
        format!("(Gtk.Box :id a (Gtk.ScrolledWindow {button}))"),
    ] {
        model(&format!("(Gtk.SizeGroup (widgets a b))\n{widget}"));
    }
    // in different groups
    model(
        "(Gtk.SizeGroup (widgets a))\n(Gtk.SizeGroup (widgets b))\n(Gtk.Box :id a (Gtk.Box :id b))",
    );
}

#[test]
fn a_template_can_hold_the_forms_of_the_type_it_extends() {
    for source in [
        "(template T :extends Gtk.SizeGroup (widgets a))\n(Gtk.Box :id a)",
        "(template T (widgets a) :extends Gtk.SizeGroup)\n(Gtk.Box :id a)",
    ] {
        let template = model(source).template.expect("a template");
        assert_eq!(template.body.tags[0].name, "widgets", "{source}");
    }
    for source in [
        "(template T :extends Gtk.Box (widgets a))",
        "(template T :extends app.SizeGroup (widgets a))",
    ] {
        let expected = ErrorKind::MisplacedForm(Form::Widgets);
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn styles_become_a_style_tag() {
    let label = object("(Gtk.Label :css-classes [\"a\"] (styles \"pill\" \"b\"))");
    assert_eq!(property_names(&label.body), ["css-classes"]);
    insta::assert_snapshot!(label.body.tags[0].to_edn().to_string());

    let errors = errors("(Gtk.Label (styles \"a\" b [\"c\"]))");
    let kinds: Vec<_> = errors.iter().map(|e| e.kind.clone()).collect();
    let place = Place::Styles;
    let expected =
        [Found::Symbol, Found::Vector].map(|found| ErrorKind::UnexpectedForm { found, place });
    assert_eq!(kinds, expected);
}

#[test]
fn responses_become_one_tag() {
    let responses = "(response cancel \"Cancel\")
        (response wipe (_ \"Wipe\") :enabled false :appearance destructive)";
    let alert = object(&format!("(Adw.AlertDialog {responses})"));
    let printed = printed(&alert.body.tags, |tag| tag.to_edn());
    insta::assert_snapshot!(printed.join("\n"));

    let message = object(&format!("(Adw.MessageDialog {responses})"));
    assert_eq!(message.body.tags.len(), 1);
    // each dialog has names of its own, which are not ids of the file
    model(
        "(Adw.AlertDialog (response a \"A\"))
         (Adw.AlertDialog (response a \"A\"))
         (Gtk.Box :id a)",
    );
    model("(template T :extends Adw.AlertDialog (response a \"A\"))");
}

#[test]
fn response_errors() {
    for (options, code, start, end) in [
        (":appearance destrutive", "unknown-appearance", 46, 56),
        (":appearance \"destructive\"", "wrong-value-type", 46, 59),
        (":enabled 1", "wrong-value-type", 43, 44),
        (":enable true", "unknown-option", 34, 41),
        ("suggested", "unexpected-form", 34, 43),
    ] {
        let source = format!("(Adw.AlertDialog (response a \"A\" {options}))");
        let error = error(&source);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
    let error = error("(Adw.AlertDialog (response a \"A\") (response a \"B\"))");
    assert_eq!(error.kind.code(), "duplicate-response");
    assert_eq!(location(error.span), [1, 35, 1, 51]);
}

#[test]
fn marks_become_one_tag() {
    let marks = "(mark -1) (mark 0 (_ \"Origin\") :position top) (mark 1.5 \"More\")";
    let scale = object(&format!("(Gtk.Scale {marks})"));
    let printed = printed(&scale.body.tags, |tag| tag.to_edn());
    insta::assert_snapshot!(printed.join("\n"));
    model("(template T :extends Gtk.Scale (mark 1 :position left))");
}

#[test]
fn mark_errors() {
    for (options, code, start, end) in [
        (":position topp", "unknown-position", 30, 34),
        (":position \"top\"", "wrong-value-type", 30, 35),
        (":positon top", "unknown-option", 20, 28),
        ("top", "unexpected-form", 20, 23),
        ("\"a\" \"b\"", "unexpected-form", 24, 27),
    ] {
        let source = format!("(Gtk.Scale (mark 1 {options}))");
        let error = error(&source);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
}

#[test]
fn a_condition_becomes_one_string() {
    for (condition, expected) in [
        (":max-width 500sp", "max-width: 500sp"),
        (":max-width 500", "max-width: 500px"),
        (":min-height 1.5pt", "min-height: 1.5pt"),
        (":max-height 0.5", "max-height: 0.5px"),
        (":min-aspect-ratio 4/3", "min-aspect-ratio: 4/3"),
        (":max-aspect-ratio 2", "max-aspect-ratio: 2/1"),
        (
            "(and :min-width 4px :max-width 8px)",
            "min-width: 4px and max-width: 8px",
        ),
        (
            "(or :max-width 4sp (and :max-height 3sp :min-width 6sp) :min-width 9sp)",
            "max-width: 4sp or (max-height: 3sp and min-width: 6sp) or min-width: 9sp",
        ),
        (
            "(and (or :max-width 1 :max-height 2) (or :min-width 3 :min-height 4))",
            "(max-width: 1px or max-height: 2px) and (min-width: 3px or min-height: 4px)",
        ),
    ] {
        let short = object(&format!("(Adw.Breakpoint (condition {condition}))"));
        let long = object(&format!("(Adw.Breakpoint (tag condition \"{expected}\"))"));
        let [short, long] = [short, long].map(|o| o.body.tags[0].to_edn().to_string());
        assert_eq!(short, long, "{condition}");
    }
    // `condition` is an ordinary name for a property elsewhere
    object("(app.Rule :condition \"x\")");
}

#[test]
fn condition_errors() {
    for (form, code, start, end) in [
        ("(condition \"max-width: 1sp\")", "unexpected-form", 28, 44),
        ("(condition 500sp)", "unexpected-form", 28, 33),
        ("(condition (Gtk.Box))", "unexpected-form", 28, 37),
        ("(condition :max-widht 1)", "unknown-option", 28, 38),
        ("(condition :max-width)", "missing-value", 28, 38),
        ("(condition :max-width 1em)", "invalid-test-value", 39, 42),
        ("(condition :max-width 1SP)", "invalid-test-value", 39, 42),
        ("(condition :max-width sp)", "invalid-test-value", 39, 41),
        ("(condition :max-width -1)", "invalid-test-value", 39, 41),
        ("(condition :max-width -1sp)", "invalid-test-value", 39, 43),
        (
            "(condition :max-width \"1sp\")",
            "invalid-test-value",
            39,
            44,
        ),
        ("(condition :max-width 4/3)", "invalid-test-value", 39, 42),
        (
            "(condition :max-aspect-ratio 1.5)",
            "invalid-test-value",
            46,
            49,
        ),
        (
            "(condition :max-aspect-ratio 4/0)",
            "invalid-test-value",
            46,
            49,
        ),
        (
            "(condition :max-aspect-ratio 4sp)",
            "invalid-test-value",
            46,
            49,
        ),
        (
            "(condition :max-width 1 :min-width 2)",
            "ungrouped-tests",
            41,
            53,
        ),
        // one mistake, not two
        (
            "(condition :max-width 1 :max-width 2)",
            "duplicate-option",
            41,
            51,
        ),
        (
            "(condition (or :max-width 1 :max-width 2))",
            "duplicate-option",
            45,
            55,
        ),
        (
            "(condition (or :max-width 1 :min-width x))",
            "invalid-test-value",
            56,
            57,
        ),
        (
            ":condition \"max-width: 1sp\"",
            "condition-as-property",
            17,
            27,
        ),
    ] {
        let source = format!("(Adw.Breakpoint {form})");
        let error = error(&source);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
    for first in ["(condition :max-width 1)", "(tag condition \"x\")"] {
        let source = format!("(Adw.Breakpoint {first} (condition :max-width 2))");
        assert_eq!(error(&source).kind.code(), "multiple-conditions");
    }
}

#[test]
fn set_becomes_setter_tags() {
    let source = "(Gtk.Box :id a)
        (Adw.Breakpoint
          (set a :b \"s\" :c 1 :d 1.5 :e true :f sym :g (_ \"Hi\")))";
    let breakpoint = &model(source).objects[1];
    let printed = printed(&breakpoint.body.tags, |tag| tag.to_edn());
    insta::assert_snapshot!(printed.join("\n"));
}

#[test]
fn unset_becomes_empty_setters() {
    let short = "(unset a :child :tooltip-text)";
    let long = "(tag setter :object a :property child)
        (tag setter :object a :property tooltip-text)";
    let [short, long] = [short, long].map(|form| {
        let source = format!("(Gtk.Box :id a) (Adw.Breakpoint {form})");
        printed(&model(&source).objects[1].body.tags, |tag| tag.to_edn())
    });
    assert_eq!(short, long);
}

#[test]
fn unset_errors() {
    for (form, code, start, end) in [
        ("(unset bax :b)", "unknown-id", 24, 27),
        ("(unset a :b 1)", "unexpected-form", 29, 30),
        ("(unset a :b nil)", "unexpected-form", 29, 32),
        ("(unset a :b :b)", "duplicate-attribute", 29, 31),
    ] {
        let source = format!("(Adw.Breakpoint {form})\n(Gtk.Box :id a)");
        let error = error(&source);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
}

#[test]
fn nil_is_not_a_value() {
    for source in [
        "(Gtk.Box :a nil)",
        "(Gtk.Box :a [nil])",
        "(Gtk.Box :id nil)",
        "(Gtk.Box (tag x :a nil))",
        "(Gtk.Box (margins :all nil))",
        "(Gtk.Box (layout :column nil))",
        "(Adw.Breakpoint (condition :max-width nil))",
        "(Adw.Breakpoint :id b (set b :child nil))",
        "(menu :id m (item :label nil))",
    ] {
        assert_eq!(error(source).kind, ErrorKind::NilValue, "{source}");
    }
}

#[test]
fn set_errors() {
    for (form, code, start, end) in [
        // an unknown object is reported at the id
        ("(set bax :b 1)", "unknown-id", 22, 25),
        ("(set a :b [x])", "wrong-value-type", 27, 30),
        ("(set a :b (_ 1))", "malformed-form", 27, 32),
        ("(set a b)", "unexpected-form", 24, 25),
    ] {
        let source = format!("(Adw.Breakpoint {form})\n(Gtk.Box :id a)");
        let error = error(&source);
        assert_eq!(error.kind.code(), code, "{source}");
        assert_eq!(location(error.span), [1, start, 1, end], "{source}");
    }
}

// --- Menus -----------------------------------------------------------------

#[test]
fn a_menu() {
    let source = "(menu :id primary-menu
        (section
          (item :label (_ \"Preferences\" :context \"c\") :action \"app.preferences\")
          (item :n 1 :f 1.5 :b true :s sym))
        (submenu :label (_ \"Sort\") :icon \"view-sort\"
          (item :label \"By Name\")
          (section (item :label \"Nested\")))
        (item :label \"Direct\"))
      (menu :id empty)";
    let model = model(source);
    let printed = printed(&model.menus, |menu| menu.to_edn());
    insta::assert_snapshot!(printed.join("\n"));
}

#[test]
fn menu_spans() {
    let model = model("(menu :id m\n  (section\n    (item :label \"x\")))");
    let menu = &model.menus[0];
    let MenuChild::Section(section) = &menu.children[0] else {
        panic!("not a section")
    };
    let MenuChild::Item(item) = &section.children[0] else {
        panic!("not an item")
    };
    assert_eq!(location(menu.span), [1, 1, 3, 24]);
    assert_eq!(location(section.span), [2, 3, 3, 23]);
    assert_eq!(location(item.span), [3, 5, 3, 22]);
}

#[test]
fn unexpected_things_in_a_menu() {
    for source in [
        "(menu :id m \"x\")",
        "(menu :id m 1)",
        "(menu :id m [a])",
        "(menu :id m sym)",
        "(menu :id m {:label \"x\"})",
        "(menu m)",
        "(menu :id m (Gtk.Box))",
        "(menu :id m (section \"x\"))",
        "(menu :id m (section (Gtk.Box)))",
        // a menu only has an id; the pair is reported once
        "(menu :id m :label \"x\" (item :label \"y\"))",
    ] {
        let error = error(source);
        let ErrorKind::UnexpectedForm { place, .. } = error.kind else {
            panic!("{source}: {error:?}")
        };
        assert_eq!(place, Place::Menu, "{source}");
    }
    assert_eq!(codes("(menu :id m (section (item)))"), ["empty-menu-item"]);
}

#[test]
fn a_menu_at_the_top_level_needs_an_id() {
    for source in ["(menu)", "(menu (item :label \"x\"))"] {
        assert_eq!(error(source).kind, ErrorKind::MissingMenuId, "{source}");
    }
}

#[test]
fn a_menu_as_a_value() {
    let source = "(Gtk.Box
        (Gtk.MenuButton :menu-model (menu (item :label \"About\")))
        (Gtk.MenuButton :menu-model (menu :id shared))
        (Gtk.MenuButton :menu-model shared))";
    let model = model(source);
    assert!(model.menus.is_empty());
    let values: Vec<String> = model.objects[0]
        .body
        .children
        .iter()
        .flat_map(|button| properties(&button.body))
        .collect();
    insta::assert_snapshot!(values.join("\n"));
}

#[test]
fn menu_properties_refer_to_ids() {
    model("(Gtk.MenuButton :menu-model main)\n(menu :id main)");
    model("(Gtk.Entry :extra-menu main)\n(menu :id main)");
    // an object can be a menu too
    model("(Gtk.MenuButton :menu-model main)\n(app.MyMenu :id main)");
    for source in [
        "(Gtk.MenuButton :menu-model mian)\n(menu :id main)",
        "(Gtk.Entry :extra-menu mian)\n(menu :id main)",
        "(Gtk.Box :id b)\n(menu :id main)\n(Adw.Breakpoint (set b :menu-model mian))",
    ] {
        let expected = ErrorKind::UnknownId {
            name: "mian".to_string(),
            suggestion: Some("main".to_string()),
        };
        assert_eq!(error(source).kind, expected, "{source}");
    }
}

#[test]
fn menu_item_keys_and_values() {
    for (source, found) in [
        ("(menu :id m (item \"x\"))", Found::String),
        ("(menu :id m (item {:label \"x\"}))", Found::Map),
        ("(menu :id m (item (item :label \"x\")))", Found::List),
    ] {
        let place = Place::MenuItem;
        let expected = ErrorKind::UnexpectedForm { found, place };
        assert_eq!(error(source).kind, expected, "{source}");
    }
    for (value, found) in [
        ("[a]", Found::Vector),
        ("{:a 1}", Found::Map),
        ("(Gtk.Box)", Found::List),
    ] {
        let expected = ErrorKind::WrongValueType {
            keyword: "label".to_string(),
            expected: Expected::Text,
            found,
        };
        let source = format!("(menu :id m (item :label {value}))");
        assert_eq!(error(&source).kind, expected, "{source}");
    }
}

// --- Reporting -------------------------------------------------------------

#[test]
fn all_errors_are_collected_in_source_order() {
    assert_eq!(
        codes("(Gtk.Box :b)\n(Gtk.Box :d 1 :d 2)\n42"),
        ["missing-value", "duplicate-property", "unexpected-form"]
    );
    let lines: Vec<usize> = errors("(Gtk.Box (:top 1))\n(Gtk.Box :c)\n(Gtk.Box \"x\")")
        .iter()
        .map(|error| error.span.start.line)
        .collect();
    assert_eq!(lines, [1, 2, 3]);
}

#[test]
fn reference_errors_wait_until_the_structure_is_clean() {
    let unknown = "(Gtk.Label :label (bind nobody :x))";
    assert_eq!(codes(unknown), ["unknown-id"]);
    assert_eq!(
        codes(&format!("{unknown}\n(Gtk.Box :d)")),
        ["missing-value"]
    );
}

// --- Habits from other languages -------------------------------------------

#[test]
fn a_keyword_as_a_value() {
    for (source, keyword, found) in [
        (
            "(Gtk.Box :orientation :vertical)",
            "orientation",
            "vertical",
        ),
        (
            "(Gtk.Box :orientation :vertical :spacing 6)",
            "orientation",
            "vertical",
        ),
        ("(Gtk.Box :id :main)", "id", "main"),
        ("(menu :id m (item :label :open))", "label", "open"),
    ] {
        let error = error(source);
        let (keyword, found) = (keyword.to_string(), found.to_string());
        assert_eq!(error.kind, ErrorKind::KeywordAsValue { keyword, found });
    }
    // the second one has a value, so the first one is what is missing
    assert_eq!(
        codes("(Gtk.Box :orientation :spacing 6)"),
        ["missing-value"]
    );
}

#[test]
fn a_property_without_a_colon() {
    for source in [
        "(Gtk.Box spacing 6)",
        "(Gtk.Box :id a margin-top 6 :spacing 2)",
    ] {
        assert_eq!(codes(source), ["property-without-colon"], "{source}");
    }
    for source in ["(Gtk.Box spacing)", "(template T Gtk.Box)"] {
        assert_eq!(codes(source), ["unexpected-form"], "{source}");
    }
}

#[test]
fn a_list_that_is_not_an_object() {
    for (source, expected) in [
        ("(Gtk.Button (clicked save))", Some(Guess::Signal)),
        (
            "(Gtk.Button (clicked save :after true))",
            Some(Guess::Signal),
        ),
        ("(Gtk.Box (top (Gtk.Label)))", Some(Guess::Relation)),
        (
            "(Gtk.Box (top (Gtk.Label) (Gtk.Label)))",
            Some(Guess::Relation),
        ),
        ("(Gtk.Box (Label (Gtk.Label)))", None),
        ("(Gtk.Box (label :label \"a\"))", None),
        ("(Gtk.Box (label))", None),
    ] {
        let ErrorKind::InvalidTypeName { guess, .. } = error(source).kind else {
            panic!("{source}")
        };
        assert_eq!(guess, expected, "{source}");
    }
    // what is inside is still checked
    let source = "(Gtk.Box (top (Gtk.Label :label)))";
    assert_eq!(codes(source), ["invalid-type-name", "missing-value"]);
}

#[test]
fn a_library_with_other_capital_letters() {
    let error = error("(gtk.Box)\n(Gtk.Box)\n(using Gtk 4.0)");
    let (library, declared) = ("gtk".to_string(), "Gtk".to_string());
    assert_eq!(error.kind, ErrorKind::MisspeltLibrary { library, declared });
}
