//! What the backend says of itself, without asking the portal machine.

use std::collections::HashMap;

use zvariant::OwnedValue;

use crate::{PATH, PORTALS, REQUEST, SCREENSHOT};

/// The properties of an interface at `path`, answered here so the frontend's start,
/// which reads them all, does not start the portal machine.
pub(super) fn properties(path: &str, interface: &str) -> HashMap<&'static str, OwnedValue> {
    let mut properties = HashMap::new();
    let version: u32 = match interface {
        // derisk's, with PickColor.
        SCREENSHOT if path == PATH => 2,
        // With the `Created` signal.
        REQUEST if path != PATH => 2,
        _ => return properties,
    };
    properties.insert("version", OwnedValue::from(version));
    properties
}

pub(super) fn introspection(path: &str) -> String {
    let mut xml = String::from(
        "<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\" \"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\">\n<node>\n",
    );
    if path == PATH {
        for (interface, _) in PORTALS {
            xml.push_str(&format!("  <interface name=\"{interface}\"/>\n"));
        }
    }
    xml.push_str("</node>\n");
    xml
}
