//! The compilation pipeline.

use crate::ast::Node;
use crate::error::Error;
use crate::model::Model;
use crate::{analyzer, reader};

pub struct Compilation {
    /// The syntax tree, or `None` if the source could not be read.
    pub forms: Option<Vec<Node>>,
    /// The model, or every error that was found, in source order.
    pub model: Result<Model, Vec<Error>>,
}

/// Runs `source` through every stage, stopping after the first one that finds
/// problems.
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
