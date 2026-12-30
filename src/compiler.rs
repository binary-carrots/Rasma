//! The compilation pipeline.

use std::path::PathBuf;

use crate::ast::Node;
use crate::error::{Error, ErrorKind};
use crate::gir::{LoadError, Repository};
use crate::model::{Model, Using};
use crate::{analyzer, checker, reader};

pub struct Compilation {
    /// The syntax tree, or `None` if the source could not be read.
    pub forms: Option<Vec<Node>>,
    /// The model, or every error that was found, in source order.
    pub model: Result<Model, Vec<Error>>,
}

/// Runs `source` through the stages that only need the source, stopping after the
/// first one that finds problems. [`check`] is the next one.
pub fn compile(source: &str) -> Compilation {
    match reader::read_all(source) {
        Ok(forms) => Compilation {
            model: analyzer::analyze(&forms, source),
            forms: Some(forms),
        },
        Err(error) => Compilation {
            forms: None,
            model: Err(vec![error]),
        },
    }
}

/// Checks `model` against the GIR files of the libraries it uses, which are
/// looked for in the folders of `path`. Returns every error in source order.
pub fn check(model: &Model, path: &[PathBuf]) -> Result<Vec<Error>, LoadError> {
    let types = load(&model.usings, path)?;
    Ok(checker::check(model, &types))
}

/// Adds what the GIR files know to the errors that [`compile`] found in `source`.
/// They are only read if that helps, and without them the errors stay the same.
pub fn explain(errors: &mut [Error], forms: &[Node], source: &str, path: &[PathBuf]) {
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
