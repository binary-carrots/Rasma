//! What the types of GTK and other libraries have, from their GIR files.
//!
//! Nothing here knows about the rest of Rasma, so this folder could become a
//! library of its own. Types are called `Gtk.Button`, and every name is
//! compared exactly as the GIR file spells it.

mod load;
mod parse;

pub use load::{LoadError, search_path};

use std::collections::{BTreeMap, BTreeSet};

/// The types of the libraries that were loaded, and of those they include.
#[derive(Debug, Default)]
pub struct Repository {
    types: BTreeMap<String, Type>,
    /// The version of each library that was loaded.
    versions: BTreeMap<String, String>,
    /// Libraries that another one includes, but that have no GIR file here.
    /// Some systems do not have one for `cairo`, for example.
    pub missing: BTreeSet<String>,
}

/// A class or an interface.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Type {
    pub name: String,
    pub is_interface: bool,
    pub parent: Option<String>,
    /// The interfaces of a class, or what an interface requires.
    pub interfaces: Vec<String>,
    pub properties: Vec<Property>,
    pub signals: Vec<Signal>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Property {
    pub name: String,
    /// A type like `Gtk.Align`, or a basic one like `gint` or `utf8`. `None`
    /// for an array.
    pub type_name: Option<String>,
    pub writable: bool,
    /// The version of the library that added it, if the file says so.
    pub since: Option<String>,
    pub deprecated: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Signal {
    pub name: String,
    pub since: Option<String>,
    pub deprecated: bool,
}

impl Repository {
    pub fn get(&self, name: &str) -> Option<&Type> {
        self.types.get(name)
    }

    /// The type called `name` and everything it inherits from, the closest
    /// first: its interfaces, then its parent, and so on. What is not loaded is
    /// left out.
    pub fn lineage(&self, name: &str) -> Vec<&Type> {
        let mut found: Vec<&Type> = Vec::new();
        self.add_lineage(name, &mut found);
        found
    }

    fn add_lineage<'a>(&'a self, name: &str, found: &mut Vec<&'a Type>) {
        let Some(this) = self.get(name) else { return };
        // two types can share an interface
        if found.iter().any(|known| known.name == this.name) {
            return;
        }
        found.push(this);
        for next in this.interfaces.iter().chain(&this.parent) {
            self.add_lineage(next, found);
        }
    }

    pub fn is_a(&self, name: &str, ancestor: &str) -> bool {
        self.lineage(name).iter().any(|t| t.name == ancestor)
    }

    /// The properties of a type, inherited ones too, with the type each comes
    /// from. A property that is defined again hides the inherited one.
    pub fn properties(&self, name: &str) -> BTreeMap<&str, (&Type, &Property)> {
        let mut found = BTreeMap::new();
        for owner in self.lineage(name) {
            for property in &owner.properties {
                found
                    .entry(property.name.as_str())
                    .or_insert((owner, property));
            }
        }
        found
    }

    /// The signals of a type, like [`Repository::properties`].
    pub fn signals(&self, name: &str) -> BTreeMap<&str, (&Type, &Signal)> {
        let mut found = BTreeMap::new();
        for owner in self.lineage(name) {
            for signal in &owner.signals {
                found.entry(signal.name.as_str()).or_insert((owner, signal));
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
