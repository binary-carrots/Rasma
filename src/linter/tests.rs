use super::lint;
use crate::compiler::compile;

/// The code of each warning, and the source it points at.
fn found(source: &str) -> Vec<(&'static str, String)> {
    let source = format!("{source}\n(using Gtk 4.0)");
    let model = compile(&source, None).model;
    let model = model.unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    lint(&model)
        .iter()
        .map(|w| (w.kind.code(), w.span.text(&source).to_string()))
        .collect()
}

#[test]
fn text_that_cannot_be_translated() {
    for source in [
        "(Gtk.Label :label \"a\")",
        "(Gtk.FileFilter :name \"a\")",
        "(Gtk.ListItem :accessible-label \"a\")",
        "(app/Row :title \"a\")",
        "(template T :extends Gtk.Window :title \"a\")",
        "(Gtk.Box (:top (Gtk.Label :label \"a\")))",
        "(Gtk.Button :child (Gtk.Label :label \"a\"))",
        "(Gtk.BuilderListItemFactory (template Gtk.ListItem :child (Gtk.Label :label \"a\")))",
        "(Gtk.Label :label (bind (try (lookup this :as app/Song :title) \"a\")))",
        "(Gtk.StringList (strings \"a\" (_ \"b\")))",
        "(Gtk.Scale (mark 0 \"a\"))",
        "(Adw.AlertDialog (response ok \"a\"))\n(using Adw 1)",
        "(Gtk.Label :id l)\n(Adw.Breakpoint (set l :label \"a\"))\n(using Adw 1)",
        "(Gtk.Box (accessibility :label \"a\"))",
        "(menu :id m (item :label \"a\" :action \"app.a\"))",
        "(menu :id m (section :label \"a\"))",
        "(menu :id m (submenu (item :label \"a\")))",
        "(Gtk.MenuButton :menu-model (menu (item :label \"a\")))",
    ] {
        let expected = [("untranslated-text", "\"a\"".to_string())];
        assert_eq!(found(source), expected, "{source}");
    }
}

#[test]
fn text_that_is_fine() {
    for source in [
        "(Gtk.Label :label (_ \"a\"))",
        // nothing to translate
        "(Gtk.Label :label \"0:00\")",
        "(Gtk.Label :label \"\")",
        "(Gtk.Label :label 12)",
        // not for people
        "(Gtk.Label :name \"a\")",
        "(Gtk.Image :icon-name \"a\")",
        "(Gtk.Box (styles \"a\"))",
        "(Gtk.Box (accessibility :key-shortcuts \"a\"))",
        "(menu :id m (item :label (_ \"a\") :action \"app.a\" :target \"b\"))",
        "(Gtk.Label :label (bind (closure f \"a\" :returns string)))",
    ] {
        assert_eq!(found(source), [], "{source}");
    }
}

#[test]
fn unused_libraries() {
    let using = "(using Adw 1)";
    let expected = [("unused-library", using.to_string())];
    assert_eq!(found(using), expected);
    assert_eq!(found(&format!("{using}\n(Gtk.Box)")), expected);
    for used in [
        "(Adw.Bin)",
        "(template T :extends Adw.Bin)",
        "(Gtk.Label :label (bind (lookup this :as Adw.Bin :name)))",
        "(Gtk.Label :label (bind (closure f :returns Adw.Bin)))",
    ] {
        assert_eq!(found(&format!("{using}\n{used}")), [], "{used}");
    }
}

#[test]
fn warnings_are_in_source_order() {
    let source = "(Gtk.Label :label \"a\")\n(using Adw 1)\n(Gtk.Label :label \"b\")";
    let codes: Vec<_> = found(source).into_iter().map(|(code, _)| code).collect();
    let expected = ["untranslated-text", "unused-library", "untranslated-text"];
    assert_eq!(codes, expected);
}
