//! Finds libraries that are declared and never used.

use crate::model::Model;
use crate::warning::{Warning, WarningKind};

/// GTK is left out, because every file with something in it needs it.
pub fn unused(model: &Model) -> Vec<Warning> {
    let usings = model.usings.iter();
    usings
        .filter(|using| !using.is_used && using.library != "Gtk")
        .map(|using| Warning {
            kind: WarningKind::UnusedLibrary {
                library: using.library.clone(),
            },
            span: using.span,
        })
        .collect()
}
