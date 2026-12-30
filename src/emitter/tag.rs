//! Custom elements, which every shorthand form except `margins` becomes.

use crate::model::{Tag, TagContent};
use crate::xml::Element;

use super::Emitter;

impl Emitter {
    /// A tag mirrors an XML element, so there is nothing to work out.
    pub(super) fn tag(&mut self, tag: &Tag) -> Element {
        let mut element = Element::new(&tag.name);
        for attribute in &tag.attributes {
            element = element.attribute(&attribute.name, &self.scalar(&attribute.value));
        }
        for content in &tag.content {
            element = match content {
                TagContent::Text(text) => self.text(element, text),
                TagContent::Tag(inner) => element.child(self.tag(inner)),
            };
        }
        element
    }
}
