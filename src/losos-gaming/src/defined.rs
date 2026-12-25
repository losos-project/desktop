//! The definition handed to libvirt when the machine may be defined already.
//!
//! libvirt gives a definition without a UUID a new one, and then refuses it
//! under a name another UUID has: "domain 'gaming' already exists with
//! uuid". So the machine keeps the UUID libvirt gave it the first time.

use crate::domain::{self, Spec};

/// The machine's definition, under `uuid` when it is defined already.
pub fn xml(spec: &Spec, uuid: Option<&str>) -> String {
    let xml = domain::xml(spec);
    match uuid.map(str::trim).filter(|uuid| !uuid.is_empty()) {
        Some(uuid) => xml.replacen("</name>", &format!("</name>\n  <uuid>{uuid}</uuid>"), 1),
        None => xml,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Os, Screen};

    const UUID: &str = "3a3b2c30-1da6-49c2-b4d8-2ad9034b6671";

    fn spec() -> Spec {
        Spec {
            os: Os::Windows,
            memory_mib: 16384,
            cores: 6,
            threads: 2,
            amd: true,
            functions: Vec::new(),
            pads: Vec::new(),
            inputs: Vec::new(),
            screen: Screen::LookingGlass,
            installing: false,
            media: Vec::new(),
        }
    }

    #[test]
    fn a_defined_machine_keeps_its_uuid() {
        let xml = xml(&spec(), Some(&format!("{UUID}\n\n")));
        let element = format!("<name>{}</name>\n  <uuid>{UUID}</uuid>\n", domain::NAME);
        assert!(xml.contains(&element), "{xml}");
        assert_eq!(xml.matches("<uuid>").count(), 1);
    }

    #[test]
    fn a_first_definition_leaves_the_uuid_to_libvirt() {
        assert_eq!(xml(&spec(), None), domain::xml(&spec()));
        assert!(!domain::xml(&spec()).contains("<uuid>"));
    }
}
