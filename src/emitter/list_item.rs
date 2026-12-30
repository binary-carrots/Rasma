//! The templates of list items, which a factory holds as the text of another
//! document.

use crate::model::Template;
use crate::xml::Element;

use super::Emitter;
use super::names::class_name;

impl Emitter {
    /// The property of a factory that holds `template`. Inside it, `template`
    /// means the item, and GTK does not pass on the translation domain.
    pub(super) fn item_template(&self, template: &Template) -> Element {
        let inner = Emitter {
            template: Some(class_name(&template.name)),
            domain: self.domain.clone(),
        };
        let document = inner.root().child(inner.template(template));
        Element::new("property")
            .attribute("name", "bytes")
            .document(document)
    }
}
