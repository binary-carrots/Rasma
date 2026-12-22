//! The command line interface.

use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use clap::Parser;

use crate::ast;
use crate::compiler::{self, Compilation};
use crate::render::{self, RenderOptions};

/// Check a Rasma file and report its errors.
#[derive(Parser)]
#[command(name = "rasma", version)]
struct Args {
    /// The file to read
    #[arg(value_name = "FILE.rsm")]
    file: PathBuf,

    /// Print the syntax tree
    #[arg(long)]
    ast: bool,

    /// Print the model the analyzer builds
    #[arg(long)]
    model: bool,

    /// Show at most N errors
    #[arg(long, value_name = "N", default_value = "3")]
    max_errors: NonZeroUsize,
}

/// What a run of the program produced. The exit code is 0 for a file without
/// errors, 1 for a file with errors, and 2 if there was nothing to check.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub exit: u8,
    pub out: String,
    pub err: String,
}

/// Runs the command line interface. `args` starts with the program name. This
/// does not print or exit, so it can be tested.
pub fn run<I, T>(args: I) -> Outcome
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match Args::try_parse_from(args) {
        Ok(args) => run_file(&args),
        Err(error) => {
            let text = error.render().to_string().trim_end().to_string();
            // --help and --version arrive as errors too
            let (out, err) = if error.use_stderr() {
                (String::new(), text)
            } else {
                (text, String::new())
            };
            Outcome {
                exit: if error.use_stderr() { 2 } else { 0 },
                out,
                err,
            }
        }
    }
}

fn run_file(args: &Args) -> Outcome {
    let source = match std::fs::read_to_string(&args.file) {
        Ok(source) => source,
        Err(error) => {
            return Outcome {
                exit: 2,
                out: String::new(),
                err: format!("Could not read {}: {error}", args.file.display()),
            };
        }
    };

    let result = compiler::compile(&source);
    let out = output(&result, args);
    match &result.model {
        Ok(_) => Outcome {
            exit: 0,
            out,
            err: String::new(),
        },
        Err(errors) => Outcome {
            exit: 1,
            out,
            err: render::render_errors(
                errors,
                &source,
                &RenderOptions {
                    file: Some(&args.file.display().to_string()),
                    max: Some(args.max_errors.get()),
                    more: Some("Fix the ones above first, or use --max-errors to see more."),
                },
            ),
        },
    }
}

/// The trees that were asked for, or a one-line summary when the source is
/// fine and nothing was asked for.
fn output(result: &Compilation, args: &Args) -> String {
    let mut parts = Vec::new();
    if let (true, Some(forms)) = (args.ast, &result.forms) {
        let trees: Vec<String> = forms.iter().map(ast::format_tree).collect();
        parts.push(trees.join("\n"));
    }
    if let (true, Ok(model)) = (args.model, &result.model) {
        parts.push(model.to_edn_text());
    }
    if parts.is_empty() && result.model.is_ok() {
        parts.push(summary(
            &args.file,
            result.forms.as_ref().map_or(0, Vec::len),
        ));
    }
    parts.join("\n\n")
}

fn summary(file: &Path, count: usize) -> String {
    format!(
        "OK: {} ({})",
        file.display(),
        render::plural(count, "top-level form")
    )
}
