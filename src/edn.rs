//! Printing data as EDN, for debugging output.

use std::fmt;

const WIDTH: usize = 80;

pub enum Edn {
    Nil,
    Boolean(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Symbol(String),
    Keyword(&'static str),
    Vector(Vec<Edn>),
    /// A map with keyword keys, printed in this order.
    Map(Vec<(&'static str, Edn)>),
}

/// `text` as a string literal, with quotes and escapes.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            _ => out.push(character),
        }
    }
    out.push('"');
    out
}

impl fmt::Display for Edn {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.format(0))
    }
}

impl Edn {
    /// Text that starts at column `indent`: on one line if it fits, otherwise
    /// with every item on a line of its own.
    fn format(&self, indent: usize) -> String {
        let flat = self.flat();
        if indent + flat.chars().count() <= WIDTH {
            return flat;
        }
        let separator = format!("\n{}", " ".repeat(indent + 1));
        match self {
            Edn::Vector(items) => {
                let items: Vec<String> = items.iter().map(|item| item.format(indent + 1)).collect();
                format!("[{}]", items.join(&separator))
            }
            Edn::Map(entries) => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| {
                        let value = value.format(indent + key.len() + 3);
                        format!(":{key} {value}")
                    })
                    .collect();
                format!("{{{}}}", entries.join(&separator))
            }
            _ => flat,
        }
    }

    fn flat(&self) -> String {
        match self {
            Edn::Nil => "nil".to_string(),
            Edn::Boolean(value) => value.to_string(),
            Edn::Integer(value) => value.to_string(),
            Edn::Float(value) => format!("{value:?}"),
            Edn::String(text) => quote(text),
            Edn::Symbol(name) => name.clone(),
            Edn::Keyword(name) => format!(":{name}"),
            Edn::Vector(items) => {
                let items: Vec<String> = items.iter().map(Edn::flat).collect();
                format!("[{}]", items.join(" "))
            }
            Edn::Map(entries) => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| format!(":{key} {}", value.flat()))
                    .collect();
                format!("{{{}}}", entries.join(", "))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_data_stays_on_one_line() {
        let data = Edn::Map(vec![
            ("a", Edn::Integer(1)),
            ("b", Edn::Vector(vec![Edn::Nil, Edn::Float(4.0)])),
        ]);
        assert_eq!(data.to_string(), "{:a 1, :b [nil 4.0]}");
    }

    #[test]
    fn long_data_is_broken_and_aligned() {
        let long = || Edn::String("x".repeat(50));
        let data = Edn::Map(vec![("a", Edn::Vector(vec![long(), long()]))]);
        let x = "x".repeat(50);
        assert_eq!(data.to_string(), format!("{{:a [\"{x}\"\n     \"{x}\"]}}"));
    }

    #[test]
    fn strings_are_escaped() {
        assert_eq!(quote("a\"b\\c\n\t\r"), r#""a\"b\\c\n\t\r""#);
    }
}
