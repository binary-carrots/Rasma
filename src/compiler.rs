//! The compilation pipeline: which stages run, and in what order.

use std::path::PathBuf;

use crate::ast::Node;
use crate::error::{Error, ErrorKind};
use crate::gir::{LoadError, Repository};
use crate::model::{Model, Using};
use crate::warning::Warning;
use crate::{analyzer, checker, emitter, linter, reader};

pub struct Compilation {
    /// The syntax tree, or `None` if the source could not be read.
    pub forms: Option<Vec<Node>>,
    /// The model, or every error that was found, in source order.
    pub model: Result<Model, Vec<Error>>,
}

/// The result for a file without errors.
pub struct Output {
    pub xml: String,
    /// Every warning, in source order.
    pub warnings: Vec<Warning>,
}

/// Why there is no [`Output`].
#[derive(Debug)]
pub enum Failure {
    /// Every error that the checker found, in source order.
    Errors(Vec<Error>),
    Load(LoadError),
}

/// Runs `source` through the stages up to the model, stopping after the first one
/// that finds problems. [`finish`] does the rest. `path` has the folders to look
/// for GIR files in, which only make the errors more helpful here. `None` leaves
/// them out.
pub fn compile(source: &str, path: Option<&[PathBuf]>) -> Compilation {
    match reader::read_all(source) {
        Ok(forms) => {
            let mut model = analyzer::analyze(&forms, source);
            if let (Err(errors), Some(path)) = (&mut model, path) {
                explain(errors, &forms, source, path);
            }
            Compilation {
                model,
                forms: Some(forms),
            }
        }
        Err(error) => Compilation {
            forms: None,
            model: Err(vec![error]),
        },
    }
}

/// Runs `model` through the other stages. It was read from the file called
/// `source_name`. Without a `path`, nothing is checked against GIR files.
pub fn finish(
    model: &Model,
    source_name: &str,
    path: Option<&[PathBuf]>,
) -> Result<Output, Failure> {
    if let Some(path) = path {
        let errors = check(model, path).map_err(Failure::Load)?;
        if !errors.is_empty() {
            return Err(Failure::Errors(errors));
        }
    }
    Ok(Output {
        xml: emitter::emit(model, source_name),
        warnings: linter::lint(model),
    })
}

/// Checks `model` against the GIR files of the libraries it uses, which are
/// looked for in the folders of `path`. Returns every error in source order.
pub fn check(model: &Model, path: &[PathBuf]) -> Result<Vec<Error>, LoadError> {
    let types = load(&model.usings, path)?;
    Ok(checker::check(model, &types))
}

/// Adds what the GIR files know to the errors that the analyzer found in `source`.
/// They are only read if that helps, and without them the errors stay the same.
fn explain(errors: &mut [Error], forms: &[Node], source: &str, path: &[PathBuf]) {
    let is_type_name = |error: &Error| matches!(error.kind, ErrorKind::InvalidTypeName { .. });
    if !errors.iter().any(is_type_name) {
        return;
    }
    let usings = analyzer::declared_libraries(forms, source);
    if let Ok(types) = load(&usings, path) {
        let libraries: Vec<&str> = usings.iter().map(|u| u.library.as_str()).collect();
        checker::suggest_types(errors, &libraries, &types);
    }
}

fn load(usings: &[Using], path: &[PathBuf]) -> Result<Repository, LoadError> {
    let libraries: Vec<_> = usings
        .iter()
        .map(|using| (using.library.as_str(), using.version.as_str()))
        .collect();
    Repository::load(&libraries, path)
}
