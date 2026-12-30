//! Finds what could be better in a file without errors.
//!
//! This returns every warning. Which of them to show is up to the command line,
//! or to another program that uses this library.

mod libraries;
mod translation;

use crate::model::Model;
use crate::warning::Warning;

/// Returns every warning about `model`, in source order.
pub fn lint(model: &Model) -> Vec<Warning> {
    let mut warnings = translation::untranslated(model);
    warnings.extend(libraries::unused(model));
    warnings.sort_by_key(|warning| warning.span.start.offset);
    warnings
}

#[cfg(test)]
mod tests;
