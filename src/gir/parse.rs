//! Reads the text of one GIR file.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Error, Reader};

use super::{Choice, Choices, Property, Signal, Type};

/// What one GIR file says.
#[derive(Debug, Default)]
pub struct Library {
    /// The name and version of each library this one uses.
    pub includes: Vec<(String, String)>,
    pub types: Vec<Type>,
    pub choices: Vec<Choices>,
}

pub fn parse(text: &str) -> Result<Library, Error> {
    let mut reader = Reader::from_str(text);
    let mut library = Library::default();
    let mut namespace = String::new();
    // the class or interface being read
    let mut current: Option<Type> = None;
    // whether the next type is that of the last property
    let mut needs_type = false;

    loop {
        let event = reader.read_event()?;
        let element = match &event {
            Event::Start(element) | Event::Empty(element) => element,
            Event::End(end) => {
                if matches!(end.name().as_ref(), "class" | "interface") {
                    library.types.extend(current.take());
                }
                continue;
            }
            Event::Eof => return Ok(library),
            _ => continue,
        };
        let tag = element.name();
        let tag = tag.as_ref();
        let Some(this) = &mut current else {
            match tag {
                "include" => library.includes.push((
                    attribute(element, "name")?.unwrap_or_default(),
                    attribute(element, "version")?.unwrap_or_default(),
                )),
                "namespace" => namespace = attribute(element, "name")?.unwrap_or_default(),
                "class" | "interface" => {
                    let this = read_type(element, tag == "interface", &namespace)?;
                    // an element without content has no end
                    if matches!(event, Event::Empty(_)) {
                        library.types.push(this);
                    } else {
                        current = Some(this);
                    }
                }
                "enumeration" | "bitfield" => {
                    let name = attribute(element, "name")?.unwrap_or_default();
                    library.choices.push(Choices {
                        name: full_name(name, &namespace),
                        is_flags: tag == "bitfield",
                        values: Vec::new(),
                    });
                }
                // only the two above have these
                "member" => {
                    if let Some(choices) = library.choices.last_mut() {
                        choices.values.push(read_choice(element)?);
                    }
                }
                _ => {}
            }
            continue;
        };
        match tag {
            "implements" | "prerequisite" => {
                let name = attribute(element, "name")?;
                this.interfaces
                    .extend(name.map(|name| full_name(name, &namespace)));
            }
            "property" => {
                this.properties.push(read_property(element)?);
                needs_type = true;
            }
            "glib:signal" => this.signals.push(Signal {
                name: attribute(element, "name")?.unwrap_or_default(),
                detailed: is_set(element, "detailed")?,
                since: attribute(element, "version")?,
                deprecated: is_set(element, "deprecated")?,
            }),
            "array" => needs_type = false,
            "type" if needs_type => {
                needs_type = false;
                let name = attribute(element, "name")?;
                if let Some(property) = this.properties.last_mut() {
                    property.type_name = name.map(|name| full_name(name, &namespace));
                }
            }
            _ => {}
        }
    }
}

fn read_type(element: &BytesStart, is_interface: bool, namespace: &str) -> Result<Type, Error> {
    let name = attribute(element, "name")?.unwrap_or_default();
    let parent = attribute(element, "parent")?;
    Ok(Type {
        name: format!("{namespace}.{name}"),
        is_interface,
        parent: parent.map(|parent| full_name(parent, namespace)),
        ..Type::default()
    })
}

fn read_choice(element: &BytesStart) -> Result<Choice, Error> {
    let name = attribute(element, "name")?.unwrap_or_default();
    Ok(Choice {
        // what GTK reads, which is not always the name with other separators
        name: attribute(element, "glib:nick")?.unwrap_or_else(|| name.replace('_', "-")),
        c_name: attribute(element, "c:identifier")?.unwrap_or_default(),
    })
}

fn read_property(element: &BytesStart) -> Result<Property, Error> {
    Ok(Property {
        name: attribute(element, "name")?.unwrap_or_default(),
        type_name: None,
        writable: is_set(element, "writable")?,
        since: attribute(element, "version")?,
        deprecated: is_set(element, "deprecated")?,
    })
}

/// A GIR file leaves out the name of its own library. The basic types belong to
/// none: they start with a small letter, except for `GType`.
fn full_name(name: String, namespace: &str) -> String {
    let is_basic = name.starts_with(|c: char| c.is_ascii_lowercase()) || name == "GType";
    if is_basic || name.contains('.') {
        name
    } else {
        format!("{namespace}.{name}")
    }
}

fn attribute(element: &BytesStart, name: &str) -> Result<Option<String>, Error> {
    let found = element.try_get_attribute(name)?;
    Ok(found.map(|attribute| attribute.value.to_string()))
}

fn is_set(element: &BytesStart, name: &str) -> Result<bool, Error> {
    Ok(attribute(element, name)?.as_deref() == Some("1"))
}
