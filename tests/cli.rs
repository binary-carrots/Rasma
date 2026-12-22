//! Runs the command line interface on real files.

use std::path::PathBuf;

use rasma::cli::{Outcome, run};

/// Writes `content` to a file of its own and returns the path.
fn file(name: &str, content: impl AsRef<[u8]>) -> String {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.rsm"));
    std::fs::write(&path, content).unwrap();
    path.to_str().unwrap().to_string()
}

fn rasma(args: &[&str]) -> Outcome {
    run([&["rasma"], args].concat())
}

#[test]
fn a_valid_file() {
    let path = file("valid", "(using Gtk 4.0)\n(using Adw 1)");
    let expected = Outcome {
        exit: 0,
        out: format!("OK: {path} (2 top-level forms)"),
        err: String::new(),
    };
    assert_eq!(rasma(&[&path]), expected);

    let path = file("valid_one", "(using Gtk 4.0)");
    assert!(rasma(&[&path]).out.ends_with("(1 top-level form)"));
}

#[test]
fn the_syntax_tree() {
    let path = file(
        "tree",
        "(using Gtk 4.0)\n(Gtk.Label :label \"c\" :xalign 1)",
    );
    let result = rasma(&["--ast", &path]);
    assert_eq!(result.exit, 0);
    assert_eq!(
        result.out,
        "\
list [1:1-1:16]
  symbol using [1:2-1:7]
  symbol Gtk [1:8-1:11]
  float 4.0 [1:12-1:15]
list [2:1-2:33]
  symbol Gtk.Label [2:2-2:11]
  keyword :label [2:12-2:18]
  string \"c\" [2:19-2:22]
  keyword :xalign [2:23-2:30]
  integer 1 [2:31-2:32]"
    );
    assert_eq!(rasma(&[&path, "--ast"]), result);
}

#[test]
fn every_kind_of_node_in_the_tree() {
    let path = file("nodes", "(nil true 1.5 [] {:a b})");
    let out = rasma(&["--ast", &path]).out;
    for part in [
        "nil nil ",
        "boolean true ",
        "float 1.5 ",
        "vector [1:",
        "map [1:",
    ] {
        assert!(out.contains(part), "{part}");
    }
    assert!(out.contains("\n    keyword :a [1:19-1:21]\n    symbol b [1:22-1:23]"));
}

#[test]
fn the_tree_is_printed_even_when_the_analyzer_complains() {
    let path = file("tree_with_errors", "(using Gtk 4.0)\n(Gtk.Box :b)");
    let result = rasma(&["--ast", &path]);
    assert_eq!(result.exit, 1);
    assert!(result.out.starts_with("list [1:1-1:16]"));
    assert!(result.err.starts_with("-- MISSING VALUE"));
}

#[test]
fn the_model() {
    let path = file("model", "(using Gtk 4.0)\n(Gtk.Label :label \"Hi\")");
    let result = rasma(&["--model", &path]);
    assert_eq!(result.exit, 0);
    assert!(result.out.contains(":type \"Gtk.Label\""));
    assert!(!result.out.contains("span"));

    let both = rasma(&["--model", "--ast", &path]).out;
    assert!(both.starts_with("list ") && both.ends_with(&result.out));
}

#[test]
fn a_file_with_errors() {
    let path = file("malformed", "(Gtk.Label :label \"Hi)");
    let result = rasma(&[&path]);
    assert_eq!((result.exit, result.out.as_str()), (1, ""));
    assert!(result.err.starts_with("-- UNCLOSED STRING"));
    assert!(result.err.contains(&path));
}

#[test]
fn files_that_cannot_be_read() {
    let result = rasma(&["/no/such/file.rsm"]);
    assert_eq!(result.exit, 2);
    assert!(result.err.starts_with("Could not read /no/such/file.rsm"));

    let path = file("not_utf8", b"(a \"\xFF\")");
    let result = rasma(&[&path]);
    assert_eq!(result.exit, 2);
    assert!(result.err.starts_with(&format!("Could not read {path}")));
}

#[test]
fn usage_errors() {
    for (args, message) in [
        (vec![], "Usage: rasma"),
        (vec!["a.rsm", "b.rsm"], "'b.rsm'"),
        (vec!["--nope", "a.rsm"], "'--nope'"),
        (vec!["--max-errors", "0", "a.rsm"], "--max-errors"),
        (vec!["--max-errors", "many", "a.rsm"], "--max-errors"),
        (vec!["a.rsm", "--max-errors"], "--max-errors"),
    ] {
        let result = rasma(&args);
        assert_eq!((result.exit, result.out.as_str()), (2, ""), "{args:?}");
        assert!(result.err.contains(message), "{args:?}: {}", result.err);
    }
}

#[test]
fn help() {
    for option in ["--help", "-h"] {
        let result = rasma(&[option]);
        assert_eq!((result.exit, result.err.as_str()), (0, ""));
        assert!(result.out.contains("Usage: rasma"));
    }
}

#[test]
fn the_number_of_errors_shown() {
    let path = file(
        "four_errors",
        "(using Gtk 4.0)\n(Gtk.Box :b)\n(Gtk.Box :d)\n(Gtk.Box :f)\n(Gtk.Box :h)",
    );
    let count = |text: &str| text.matches("-- MISSING VALUE").count();

    let default = rasma(&[&path]).err;
    assert_eq!(count(&default), 3);
    assert!(default.contains("... and 1 more error not shown."));
    assert!(default.contains("--max-errors"));

    let all = rasma(&["--max-errors", "10", &path]).err;
    assert_eq!(count(&all), 4);
    assert!(!all.contains("not shown"));

    let one = rasma(&[&path, "--max-errors", "1"]).err;
    assert_eq!(count(&one), 1);
    assert!(one.contains("... and 3 more errors not shown."));
}

#[test]
fn the_examples_have_no_errors() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let result = rasma(&[path.to_str().unwrap()]);
        assert_eq!(result.exit, 0, "{}", result.err);
    }
}
