//! Lays out messages for a terminal, with the source line and carets.

use std::collections::BTreeSet;

use crate::ast::Span;
use crate::error::Error;
use crate::gir::LoadError;
use crate::message::{
    Message, Part, describe, describe_load_error, describe_warning, join_and, plural,
};
use crate::warning::Warning;

const WIDTH: usize = 80;

#[derive(Debug, Clone, Copy, Default)]
pub struct RenderOptions<'a> {
    /// A name to show in each header.
    pub file: Option<&'a str>,
    /// Show at most this many. `None` shows all.
    pub max: Option<usize>,
    /// Extra text for the line that says how many were not shown.
    pub more: Option<&'a str>,
}

/// Renders `errors`, one after the other. `source` is the text they are about.
pub fn render_errors(errors: &[Error], source: &str, options: &RenderOptions) -> String {
    render_all(errors, "more error", options, |error| {
        render_error(error, source, options.file)
    })
}

/// Like [`render_errors`], and says at the end how to hide the warnings.
pub fn render_warnings(warnings: &[Warning], source: &str, options: &RenderOptions) -> String {
    let text = render_all(warnings, "more warning", options, |warning| {
        let message = describe_warning(warning, source);
        render_message(message, source, options.file)
    });
    let codes: BTreeSet<&str> = warnings.iter().map(|w| w.kind.code()).collect();
    let codes: Vec<String> = codes
        .iter()
        .map(|code| format!("`--hide {code}`"))
        .collect();
    format!(
        "{text}\n\n{}",
        wrap(&format!(
            "The file was compiled. To hide these warnings, use {}.",
            join_and(&codes)
        ))
    )
}

fn render_all<T>(
    items: &[T],
    noun: &str,
    options: &RenderOptions,
    render: impl Fn(&T) -> String,
) -> String {
    let shown = options.max.unwrap_or(items.len()).min(items.len());
    let hidden = items.len() - shown;
    let mut parts: Vec<String> = items[..shown].iter().map(render).collect();
    if hidden > 0 {
        let more = options.more.map(|m| format!(" {m}")).unwrap_or_default();
        parts.push(format!("... and {} not shown.{more}", plural(hidden, noun)));
    }
    parts.join("\n\n")
}

pub fn render_error(error: &Error, source: &str, file: Option<&str>) -> String {
    render_message(describe(error), source, file)
}

fn render_message(message: Message, source: &str, file: Option<&str>) -> String {
    let lines = source_lines(source);
    let mut parts = vec![header(&message.title, file)];
    parts.extend(message.parts.into_iter().map(|part| match part {
        Part::Text(text) => wrap(&text),
        Part::Excerpt(span) => excerpt(&lines, span),
    }));
    parts.join("\n\n")
}

/// Breaks `text` into lines that fit in the width of a message. Code between
/// backticks stays on one line, so that it can be copied.
fn wrap(text: &str) -> String {
    let lines: Vec<String> = text.split('\n').map(wrap_line).collect();
    lines.join("\n")
}

fn wrap_line(text: &str) -> String {
    let mut out = String::new();
    let mut column = 0;
    let mut in_code = false;
    // the pieces that cannot be broken
    let pieces = text.split(|c| {
        in_code ^= c == '`';
        c == ' ' && !in_code
    });
    for piece in pieces {
        let width = piece.chars().count();
        if column > 0 && column + 1 + width > WIDTH {
            out.push('\n');
            column = 0;
        } else if column > 0 {
            out.push(' ');
            column += 1;
        }
        out.push_str(piece);
        column += width;
    }
    out
}

/// Splits on the same line breaks the reader counts: `\n`, `\r\n` and `\r`.
fn source_lines(source: &str) -> Vec<&str> {
    source
        .split('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
        .collect()
}

fn header(title: &str, file: Option<&str>) -> String {
    let left = format!("-- {title} ");
    let right = file.map(|file| format!(" {file}")).unwrap_or_default();
    let used = left.chars().count() + right.chars().count();
    let dashes = "-".repeat(WIDTH.saturating_sub(used).max(3));
    format!("{left}{dashes}{right}")
}

/// Shows the source line a span starts on, with carets under the span. A span
/// that continues on later lines is underlined to the end of its first line.
/// Tabs are copied into the padding, so that the carets stay under the right
/// characters.
fn excerpt(lines: &[&str], span: Span) -> String {
    let Span { start, end } = span;
    let line = lines.get(start.line - 1).copied().unwrap_or_default();
    let end_column = if end.line == start.line {
        end.column
    } else {
        line.chars().count() + 1
    };
    let padding: String = line
        .chars()
        .take(start.column - 1)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let carets = "^".repeat(end_column.saturating_sub(start.column).max(1));
    let gutter = format!("{}| ", start.line);
    let blank_gutter = " ".repeat(gutter.len());
    format!("{gutter}{line}\n{blank_gutter}{padding}{carets}")
}

/// Why the GIR files of the libraries could not be used, and what to do.
pub fn render_load_error(error: &LoadError) -> String {
    let reason = wrap(&describe_load_error(error));
    format!("{reason}\n\nUse --no-gir to compile without checking types and properties.")
}

#[cfg(test)]
mod tests;
