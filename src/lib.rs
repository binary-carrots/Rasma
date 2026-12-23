//! The Rasma compiler as a library.
//!
//! Nothing in the library reads files, prints or exits the process, except
//! [`cli`], which reads the file it is given. The stages, in order:
//!
//! 1. [`reader`] turns source text into a tree of [`ast::Node`]s.
//! 2. [`analyzer`] turns the tree into a [`model::Model`].
//!
//! Problems are [`error::Error`] values, and [`render`] turns them into text.

pub mod analyzer;
pub mod ast;
pub mod cli;
pub mod compiler;
mod edn;
pub mod error;
pub mod model;
pub mod reader;
pub mod render;
mod suggest;
pub mod syntax;
