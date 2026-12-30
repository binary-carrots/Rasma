//! Warnings are data, like errors. They are about files that compile, but could
//! be better, so they never stop anything.

use crate::ast::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub kind: WarningKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WarningKind {
    /// Text for people that is not in a `(_ "text")` form.
    UntranslatedText,
    /// A library that is declared, while nothing in the file is from it.
    UnusedLibrary { library: String },
}

impl WarningKind {
    /// The code of every kind, for tools that let people choose.
    pub const CODES: [&str; 2] = ["untranslated-text", "unused-library"];

    /// A short, stable name for the kind of warning. People use it to hide a
    /// kind, and so can an editor.
    pub fn code(&self) -> &'static str {
        match self {
            WarningKind::UntranslatedText => "untranslated-text",
            WarningKind::UnusedLibrary { .. } => "unused-library",
        }
    }
}
