//! The Rasma compiler as a library.
//!
//! Nothing in the library reads files, prints or exits the process, except
//! [`cli`], which reads the file it is given and writes the result, and [`gir`],
//! which reads what the types of libraries have. The stages, in order:
//!
//! 1. [`reader`] turns source text into a tree of [`ast::Node`]s.
//! 2. [`analyzer`] turns the tree into a [`model::Model`].
//! 3. [`checker`] compares the model with what the types of the libraries have.
//! 4. [`linter`] finds what could be better.
//! 5. [`emitter`] turns the model into GtkBuilder XML.
//!
//! Problems are [`error::Error`] values, and advice is a [`warning::Warning`].
//! [`message`] has the words for both, and [`render`] shows them in a terminal.

pub mod analyzer;
pub mod ast;
pub mod checker;
pub mod cli;
pub mod compiler;
mod edn;
pub mod emitter;
pub mod error;
pub mod gir;
pub mod linter;
pub mod message;
pub mod model;
mod output;
pub mod reader;
pub mod render;
mod suggest;
pub mod syntax;
pub mod warning;
mod xml;
