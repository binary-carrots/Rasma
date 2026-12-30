//! XML elements and how they are written. Nothing outside this file needs to
//! know about escaping or indentation.

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    content: Vec<Content>,
}

#[derive(Debug, Clone, PartialEq)]
enum Content {
    Text(String),
    Element(Element),
    /// Another document, which is only text to this one.
    Document(Element),
}

impl Element {
    pub fn new(name: &str) -> Element {
        Element {
            name: name.to_string(),
            attributes: vec![],
            content: vec![],
        }
    }

    pub fn attribute(mut self, name: &str, value: &str) -> Element {
        self.attributes.push((name.to_string(), value.to_string()));
        self
    }

    /// Adds the attribute only if it has a value.
    pub fn optional(self, name: &str, value: Option<&str>) -> Element {
        match value {
            Some(value) => self.attribute(name, value),
            None => self,
        }
    }

    pub fn text(mut self, text: &str) -> Element {
        self.content.push(Content::Text(text.to_string()));
        self
    }

    pub fn child(mut self, child: Element) -> Element {
        self.content.push(Content::Element(child));
        self
    }

    /// Adds a whole document, with the element `root`, as text.
    pub fn document(mut self, root: Element) -> Element {
        self.content.push(Content::Document(root));
        self
    }

    pub fn children(self, children: impl IntoIterator<Item = Element>) -> Element {
        children.into_iter().fold(self, Element::child)
    }

    /// Writes the element at `depth`. Spaces are part of a text, so an element
    /// with text in it stays on one line.
    fn write(&self, out: &mut String, depth: usize, on_one_line: bool) {
        out.push('<');
        out.push_str(&self.name);
        for (name, value) in &self.attributes {
            out.push_str(&format!(" {name}=\"{}\"", escape_attribute(value)));
        }
        if self.content.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        let has_text = self.content.iter().any(|c| matches!(c, Content::Text(_)));
        let on_one_line = on_one_line || has_text;
        for content in &self.content {
            if !on_one_line {
                new_line(out, depth + 1);
            }
            match content {
                Content::Text(text) => out.push_str(&escape(text)),
                Content::Element(element) => element.write(out, depth + 1, on_one_line),
                Content::Document(root) => out.push_str(&cdata(root, depth + 1)),
            }
        }
        if !on_one_line {
            new_line(out, depth);
        }
        out.push_str(&format!("</{}>", self.name));
    }
}

/// A whole document, with a comment above the element `root`.
pub fn document(comment: &str, root: &Element) -> String {
    let mut out = format!("{}{} -->\n", comment_start(), comment_text(comment));
    root.write(&mut out, 0, false);
    out.push('\n');
    out
}

/// Whether `document` starts with a comment that starts with `comment`.
pub fn has_comment(document: &[u8], comment: &str) -> bool {
    document.starts_with(format!("{}{comment}", comment_start()).as_bytes())
}

fn comment_start() -> String {
    format!("{DECLARATION}<!-- ")
}

/// XML does not allow two dashes in a row in a comment.
fn comment_text(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        if character == '-' && out.ends_with('-') {
            out.push(' ');
        }
        out.push(character);
    }
    out
}

fn new_line(out: &mut String, depth: usize) {
    out.push('\n');
    out.push_str(&"  ".repeat(depth));
}

/// Writes `root` in a section that needs no escaping. Such a section ends at
/// the first `]]>`, so one inside it is split over two sections.
fn cdata(root: &Element, depth: usize) -> String {
    let mut text = String::new();
    new_line(&mut text, depth + 1);
    root.write(&mut text, depth + 1, false);
    new_line(&mut text, depth);
    format!("<![CDATA[{}]]>", text.replace("]]>", "]]]]><![CDATA[>"))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Line breaks and tabs in an attribute would be read as spaces.
fn escape_attribute(text: &str) -> String {
    escape(text)
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
        .replace('\t', "&#9;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(element: &Element) -> String {
        let mut out = String::new();
        element.write(&mut out, 0, false);
        out
    }

    #[test]
    fn elements_are_indented() {
        let inner = Element::new("c").attribute("d", "1").optional("e", None);
        let element = Element::new("a").child(Element::new("b").child(inner));
        assert_eq!(
            written(&element),
            "<a>\n  <b>\n    <c d=\"1\"/>\n  </b>\n</a>"
        );
    }

    #[test]
    fn an_element_with_text_stays_on_one_line() {
        let inner = Element::new("b").child(Element::new("c"));
        let element = Element::new("a").text(" x\n").child(inner);
        assert_eq!(written(&element), "<a> x\n<b><c/></b></a>");
    }

    #[test]
    fn a_document_is_text() {
        let inner = Element::new("d").document(Element::new("e").text("]]>"));
        let element = Element::new("a").document(Element::new("b").child(inner));
        let expected = "\
<a>
  <![CDATA[
    <b>
      <d>
        <![CDATA[
          <e>]]&gt;</e>
        ]]]]><![CDATA[>
      </d>
    </b>
  ]]>
</a>";
        assert_eq!(written(&element), expected);
    }

    #[test]
    fn special_characters_are_escaped() {
        let text = "<\"a\" & 'b'>\n\t";
        let element = Element::new("a").attribute("b", text).text(text);
        assert_eq!(
            written(&element),
            "<a b=\"&lt;&quot;a&quot; &amp; 'b'&gt;&#10;&#9;\">&lt;\"a\" &amp; 'b'&gt;\n\t</a>"
        );
    }

    #[test]
    fn a_comment_never_has_two_dashes_in_a_row() {
        for (comment, expected) in [
            ("from my-app.rsm.", "from my-app.rsm."),
            ("from a--b---c-", "from a- -b- - -c-"),
        ] {
            let text = document(comment, &Element::new("a"));
            assert_eq!(text, format!("{DECLARATION}<!-- {expected} -->\n<a/>\n"));
            assert!(has_comment(text.as_bytes(), "from"));
        }
        assert!(!has_comment(b"<!-- from -->", "from"));
    }
}
