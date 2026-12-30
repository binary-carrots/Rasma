//! The compilation pipeline.

use std::path::PathBuf;

use crate::ast::Node;
use crate::error::Error;
use crate::gir::{LoadError, Repository};
use crate::model::Model;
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
    let libraries: Vec<_> = model
        .usings
        .iter()
        .map(|using| (using.library.as_str(), using.version.as_str()))
        .collect();
    let types = Repository::load(&libraries, path)?;
    Ok(checker::check(model, &types))
}
