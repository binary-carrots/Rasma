//! Finds every id in a document, with the type of what it names.

use std::collections::BTreeMap;

use crate::gir::Repository;
use crate::model::{Body, Menu, Object, Template, Value};
use crate::syntax::TEMPLATE_ID;

use super::Owner;

/// The ids of one document. An id without an owner belongs to something of which
/// the type is not known.
#[derive(Default)]
pub struct Ids(BTreeMap<String, Option<Owner>>);

impl Ids {
    /// The ids in one document. The template of a list item is a document of its
    /// own, so what is in it is left out.
    pub fn new(
        types: &Repository,
        objects: &[Object],
        template: Option<&Template>,
        menus: &[Menu],
    ) -> Ids {
        let mut ids = Ids::default();
        for object in objects {
            ids.add_object(types, object);
        }
        if let Some(template) = template {
            let owner = Owner::of_template(types, template);
            ids.0.insert(TEMPLATE_ID.to_string(), owner);
            ids.add_inside(types, &template.body);
        }
        for menu in menus {
            ids.add_menu(types, menu);
        }
        ids
    }

    fn add_object(&mut self, types: &Repository, object: &Object) {
        if let Some(id) = &object.body.id {
            let owner = Owner::new(types, &object.type_name);
            self.0.insert(id.name.clone(), owner);
        }
        self.add_inside(types, &object.body);
    }

    fn add_inside(&mut self, types: &Repository, body: &Body) {
        for object in body.objects() {
            self.add_object(types, object);
        }
        for property in &body.properties {
            if let Value::Menu(menu) = &property.value {
                self.add_menu(types, menu);
            }
        }
    }

    fn add_menu(&mut self, types: &Repository, menu: &Menu) {
        if let Some(id) = &menu.id {
            self.0.insert(id.name.clone(), Owner::of_menu(types));
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.contains_key(id)
    }

    pub fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }

    /// The type of what `id` names, if it is known.
    pub fn owner(&self, id: &str) -> Option<&Owner> {
        self.0.get(id)?.as_ref()
    }
}
