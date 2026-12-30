//! Finds the type of every object with an id.

use std::collections::BTreeMap;

use crate::gir::Repository;
use crate::model::{Body, Object, Template};
use crate::syntax::TEMPLATE_ID;

use super::{Owner, objects_in};

/// The types that are known of the ids in one document. The template of a list
/// item is a document of its own, so what is in it is left out.
pub fn owners(
    types: &Repository,
    objects: &[Object],
    template: Option<&Template>,
) -> BTreeMap<String, Owner> {
    let mut found = BTreeMap::new();
    for object in objects {
        add_object(types, object, &mut found);
    }
    if let Some(template) = template {
        let owner = Owner::of_template(types, template);
        found.extend(owner.map(|owner| (TEMPLATE_ID.to_string(), owner)));
        add_inside(types, &template.body, &mut found);
    }
    found
}

fn add_object(types: &Repository, object: &Object, found: &mut BTreeMap<String, Owner>) {
    let owner = Owner::new(types, &object.type_name);
    let id = object.body.id.as_ref().map(|id| id.name.clone());
    found.extend(id.zip(owner));
    add_inside(types, &object.body, found);
}

fn add_inside(types: &Repository, body: &Body, found: &mut BTreeMap<String, Owner>) {
    for object in objects_in(body) {
        add_object(types, object, found);
    }
}
