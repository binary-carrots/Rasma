//! Checks expressions, by working out the type of each step. GTK uses the type
//! that a property was declared with, and not that of what is in it.

use crate::error::Usage;
use crate::model::{Expression, Lookup, ReturnType};

use super::{Checker, Owner};

impl Checker<'_> {
    /// Returns the type of the objects `expression` leads to, if it is known.
    pub(super) fn expression(&mut self, expression: &Expression) -> Option<Owner> {
        match expression {
            Expression::Object(id) => self.ids.owner(id).cloned(),
            Expression::This | Expression::Constant(_) => None,
            Expression::Lookup(lookup) => self.lookup(lookup),
            Expression::Try(options) => {
                for option in options {
                    self.expression(option);
                }
                None
            }
            Expression::Closure(closure) => {
                for argument in &closure.arguments {
                    self.expression(argument);
                }
                match &closure.returns {
                    ReturnType::Basic(_) => None,
                    ReturnType::Class(name) => {
                        self.type_name(name);
                        Owner::new(self.types, name)
                    }
                }
            }
        }
    }

    fn lookup(&mut self, lookup: &Lookup) -> Option<Owner> {
        let mut source = self.expression(&lookup.source);
        if let Some(name) = &lookup.source_type {
            self.type_name(name);
            source = Owner::new(self.types, name);
        }
        let name = &lookup.property;
        let property = self.property(source, name, lookup.property_span, Usage::Lookup);
        let type_name = property?.type_name.clone()?;
        self.types.is_complete(&type_name).then_some(Owner {
            type_name,
            is_extended: false,
        })
    }
}
