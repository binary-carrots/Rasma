use super::*;
use std::path::PathBuf;

/// The folder with small GIR files, which stand in for the real ones.
fn path() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gir")]
}

fn load(libraries: &[&str]) -> Result<Repository, LoadError> {
    let libraries: Vec<_> = libraries.iter().map(|name| (*name, "1.0")).collect();
    Repository::load(&libraries, &path())
}

fn widgets() -> Repository {
    load(&["Widgets"]).expect("the test files are valid")
}

#[test]
fn a_type_inherits_across_libraries() {
    let widgets = widgets();
    let names: Vec<_> = widgets
        .lineage("Widgets.Button")
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    // each once, although two of them have the interface
    let expected = [
        "Widgets.Button",
        "Base.Named",
        "Base.Object",
        "Widgets.Widget",
    ];
    assert_eq!(names, expected);
    assert!(widgets.is_a("Widgets.Button", "Base.Object"));
    assert!(!widgets.is_a("Widgets.Widget", "Widgets.Button"));
    assert!(widgets.is_a("Base.Empty", "Base.Object"));
    assert!(widgets.lineage("Widgets.Nothing").is_empty());
}

#[test]
fn the_types_of_a_library() {
    let names: Vec<_> = widgets().names_in("Base").map(str::to_string).collect();
    assert_eq!(names, ["Base.Empty", "Base.Named", "Base.Object"]);
}

#[test]
fn a_type_can_inherit_from_what_is_not_loaded() {
    let widgets = widgets();
    assert!(widgets.is_complete("Widgets.Button"));
    assert!(!widgets.is_complete("Widgets.Partial"));
    assert!(!widgets.is_complete("Widgets.Nothing"));
}

#[test]
fn properties_with_their_owner_and_type() {
    let widgets = widgets();
    let found: Vec<_> = widgets
        .properties("Widgets.Button")
        .into_iter()
        .map(|(name, (owner, p))| (name, owner.name.as_str(), p.type_name.as_deref()))
        .collect();
    let expected = [
        ("align", "Widgets.Widget", Some("Widgets.Align")),
        ("classes", "Widgets.Widget", None),
        ("kind", "Widgets.Widget", Some("GType")),
        // its own one, and not that of the object
        ("name", "Widgets.Button", Some("utf8")),
        ("title", "Base.Named", Some("utf8")),
    ];
    assert_eq!(found, expected);
}

#[test]
fn what_is_known_about_a_property_or_signal() {
    let widgets = widgets();
    let properties = widgets.properties("Widgets.Button");
    assert_eq!(properties["title"].1.since.as_deref(), Some("1.2"));
    assert!(properties["name"].1.deprecated);
    assert!(properties["align"].1.writable && !properties["kind"].1.writable);
    let signals = widgets.signals("Widgets.Button");
    assert_eq!(
        signals.keys().copied().collect::<Vec<_>>(),
        ["clicked", "notify"]
    );
    assert_eq!(signals["clicked"].1.since.as_deref(), Some("1.4"));
}

#[test]
fn files_that_cannot_be_loaded() {
    // only included, so it may be missing
    assert_eq!(widgets().missing, BTreeSet::from(["Nowhere".to_string()]));

    let error = load(&["Nowhere"]).unwrap_err();
    assert!(matches!(error, LoadError::NotFound { file } if file == "Nowhere-1.0.gir"));
    let error = load(&["Base", "Old"]).unwrap_err();
    assert!(matches!(error, LoadError::VersionConflict { library, .. } if library == "Base"));
    let error = load(&["Broken"]).unwrap_err();
    assert!(matches!(error, LoadError::Invalid { path, .. } if path.ends_with("Broken-1.0.gir")));
}

/// Needs the development files of GTK and libadwaita. Run it with
/// `cargo test --release installed -- --ignored --nocapture`.
#[test]
#[ignore = "needs the GIR files of GTK and libadwaita"]
fn the_installed_libraries() {
    let start = std::time::Instant::now();
    let gtk = Repository::load(&[("Gtk", "4.0"), ("Adw", "1")], &search_path()).unwrap();
    println!("{} types in {:?}", gtk.types.len(), start.elapsed());
    println!("missing: {:?}", gtk.missing);
    for (name, (owner, property)) in gtk.properties("Adw.Clamp") {
        let type_name = property.type_name.as_deref().unwrap_or("an array");
        println!("{name}: {type_name}, from {}", owner.name);
    }
    assert!(gtk.is_a("Adw.Clamp", "Gtk.Widget"));
    assert!(gtk.properties("Adw.Clamp").contains_key("maximum-size"));
    assert_eq!(
        gtk.properties("Gtk.Box")["orientation"].0.name,
        "Gtk.Orientable"
    );
    assert!(gtk.signals("Gtk.Button").contains_key("clicked"));
}

#[test]
fn enums_and_flags() {
    let gtk = Repository::load(&[("Gtk", "4.0")], &path()).unwrap();
    let names = |name| {
        let choices = gtk.choices(name).unwrap();
        let names = choices.values.iter().map(|value| value.name.as_str());
        (choices.is_flags, names.collect::<Vec<_>>())
    };
    assert_eq!(names("Gtk.Align"), (false, vec!["start", "baseline-fill"]));
    assert_eq!(
        names("Gtk.InputHints"),
        (true, vec!["none", "spellcheck", "lowercase"])
    );
    let align = gtk.choices("Gtk.Align").unwrap();
    assert_eq!(align.values[0].c_name, "GTK_ALIGN_START");
    assert!(gtk.choices("Gtk.Box").is_none() && gtk.get("Gtk.Align").is_none());
}
