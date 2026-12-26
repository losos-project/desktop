//! What the backend says of itself, without asking the portal machine.

use std::collections::HashMap;

use zvariant::OwnedValue;

use crate::target::Target;
use crate::{PATH, PORTALS, REQUEST, SCREENSHOT};

/// The properties of an interface at `path`, answered here so the frontend's start,
/// which reads them all, does not start the portal machine.
pub(super) fn properties(path: &str, interface: &str) -> HashMap<&'static str, OwnedValue> {
    match interface {
        // derisk's.
        SCREENSHOT if path == PATH => HashMap::from([
            ("version", OwnedValue::from(3_u32)),
            ("AvailableTargets", OwnedValue::from(Target::available())),
        ]),
        // With the `Created` signal.
        REQUEST if path != PATH => HashMap::from([("version", OwnedValue::from(2_u32))]),
        _ => HashMap::new(),
    }
}

pub(super) fn introspection(path: &str) -> String {
    let mut xml = String::from(
        "<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\" \"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\">\n<node>\n",
    );
    if path == PATH {
        for (interface, _) in PORTALS {
            xml.push_str("  <interface name=\"");
            xml.push_str(interface);
            xml.push_str("\"/>\n");
        }
    }
    xml.push_str("</node>\n");
    xml
}
