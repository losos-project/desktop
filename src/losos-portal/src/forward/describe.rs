//! What the backend says of itself, without asking the portal machine.

use std::collections::HashMap;

use zvariant::OwnedValue;

use crate::{PATH, PORTALS, SCREENSHOT};

/// The properties of an interface, answered here so the frontend's start,
/// which reads them all, does not start the portal machine.
pub(super) fn properties(interface: &str) -> HashMap<&'static str, OwnedValue> {
    let mut properties = HashMap::new();
    // derisk's Screenshot is version 2, with PickColor.
    if interface == SCREENSHOT {
        properties.insert("version", OwnedValue::from(2u32));
    }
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
