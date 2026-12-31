//! The command line interface.

use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use clap::Parser;
use clap::builder::PossibleValuesParser;

use crate::ast;
use crate::compiler::{self, Compilation};
use crate::emitter;
use crate::error::Error;
use crate::gir;
use crate::linter;
use crate::model::Model;
use crate::output;
use crate::render::{self, RenderOptions};
use crate::warning::{Warning, WarningKind};

/// Compile a Rasma file to GtkBuilder XML.
#[derive(Parser)]
#[command(name = "rasma", version)]
struct Args {
    /// The file to read
    #[arg(value_name = "FILE.rsm")]
    file: PathBuf,

    /// Write the result here, instead of to FILE.ui
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Print the result instead of writing it
    #[arg(long, conflicts_with = "output")]
    print: bool,

    /// Print the syntax tree, and write nothing
    #[arg(long, conflicts_with = "output")]
    ast: bool,

    /// Print the model the analyzer builds, and write nothing
    #[arg(long, conflicts_with = "output")]
    model: bool,

    /// Do not check types and properties against the GIR files of the libraries
    #[arg(long)]
    no_gir: bool,

    /// Do not show warnings of this kind. Can be given more than once
    #[arg(long, value_name = "KIND", value_parser = PossibleValuesParser::new(WarningKind::CODES))]
    hide: Vec<String>,

    /// Do not show any warnings
    #[arg(long)]
    no_warnings: bool,

    /// Show at most N errors, or N warnings [default: all]
    #[arg(long, value_name = "N")]
    max_errors: Option<NonZeroUsize>,
}

/// What a run of the program produced. The exit code is 0 for a file without
/// errors, even with warnings, 1 for a file with errors, and 2 if a file could not be read or
/// written.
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
            return failure(format!("Could not read {}: {error}", args.file.display()));
        }
    };

    // some editors put an invisible mark at the start of a file
    let source = source.strip_prefix('\u{feff}').unwrap_or(&source);

    let mut result = compiler::compile(source);
    if let (Err(errors), Some(forms), false) = (&mut result.model, &result.forms, args.no_gir) {
        compiler::explain(errors, forms, source, &gir::search_path());
    }
    let mut parts = trees(&result, args);
    let file = args.file.display().to_string();
    let options = |more| RenderOptions {
        file: Some(&file),
        max: args.max_errors.map(NonZeroUsize::get),
        more: Some(more),
    };
    let wrong = |errors: &[Error], parts: Vec<String>| {
        let options = options("Fix the ones above first, or raise --max-errors.");
        Outcome {
            exit: 1,
            out: parts.join("\n\n"),
            err: render::render_errors(errors, source, &options),
        }
    };
    let model = match &result.model {
        Ok(model) => model,
        Err(errors) => return wrong(errors, parts),
    };
    let mut warnings = Vec::new();
    if args.print || parts.is_empty() {
        if !args.no_gir {
            match compiler::check(model, &gir::search_path()) {
                Ok(errors) if errors.is_empty() => {}
                Ok(errors) => return wrong(&errors, parts),
                Err(error) => return failure(render::render_load_error(&error)),
            }
        }
        match xml(model, args) {
            Ok(text) => parts.push(text),
            Err(message) => return failure(message),
        }
        warnings = linter::lint(model);
        warnings.retain(|warning| !is_hidden(warning, args));
    }
    let err = if warnings.is_empty() {
        String::new()
    } else {
        render::render_warnings(
            &warnings,
            source,
            &options("Raise --max-errors to see them."),
        )
    };
    Outcome {
        exit: 0,
        out: parts.join("\n\n"),
        err,
    }
}

fn is_hidden(warning: &Warning, args: &Args) -> bool {
    args.no_warnings || args.hide.iter().any(|code| code == warning.kind.code())
}

fn failure(message: String) -> Outcome {
    Outcome {
        exit: 2,
        out: String::new(),
        err: message,
    }
}

/// The trees that were asked for.
fn trees(result: &Compilation, args: &Args) -> Vec<String> {
    let mut parts = Vec::new();
    if let (true, Some(forms)) = (args.ast, &result.forms) {
        let trees: Vec<String> = forms.iter().map(ast::format_tree).collect();
        parts.push(trees.join("\n"));
    }
    if let (true, Ok(model)) = (args.model, &result.model) {
        parts.push(model.to_edn_text());
    }
    parts
}

/// The XML if it should be printed. Otherwise writes it to a file, and says
/// which one.
fn xml(model: &Model, args: &Args) -> Result<String, String> {
    let name = args.file.file_name().unwrap_or_default();
    let xml = emitter::emit(model, &name.to_string_lossy());
    if args.print {
        return Ok(xml.trim_end().to_string());
    }
    let path = output::write(&xml, &args.file, args.output.as_deref())?;
    Ok(format!("Wrote {}", path.display()))
}
