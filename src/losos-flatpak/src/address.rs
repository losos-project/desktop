//! The machine's vsock address, which libvirt picks at each start.

use roxmltree::Document;

/// A vsock address (CID).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Address(pub u32);

impl Address {
    /// The address in libvirt's description of a running machine.
    #[must_use]
    pub fn of(xml: &str) -> Option<Address> {
        Document::parse(xml)
            .ok()?
            .descendants()
            .find(|node| node.has_tag_name("vsock"))?
            .children()
            .find(|node| node.has_tag_name("cid"))?
            .attribute("address")?
            .parse()
            .ok()
            .map(Address)
    }
}
