//! Where a machine's parts go in libvirt, and what they are called there.
//!
//! These names are what machines made by earlier releases are known by, so
//! they stay as they were.

use crate::{Media, Template};

/// The names libvirt and the machines' readers agree on.
pub struct Names;

impl Names {
    /// The storage pool templates and disks live in: the one libvirt and
    /// virt-manager use when told nothing else.
    pub const POOL: &'static str = "default";
    /// The network machines are on: libvirt's own NAT network.
    pub const NETWORK: &'static str = "default";
    /// The XML namespace of what is recorded in a machine's `<metadata>`: the
    /// desktop reads the label from there to frame the machine's windows.
    pub const NAMESPACE: &'static str = "https://losos-project.github.io/xmlns/pm-machine/1";
    /// The machine's own disk, as the guest sees it.
    pub const DISK_TARGET: &'static str = "vda";

    /// A template's volume: its name, then enough of its digest that two
    /// images of one name never share a volume.
    #[must_use]
    pub fn template(template: &Template) -> String {
        let digest: String = template.digest.chars().take(16).collect();
        format!(
            "pm-template-{}-{digest}.{}",
            template.name,
            template.format.name()
        )
    }

    /// A CD's volume, named as a template's is.
    #[must_use]
    pub fn media(media: &Media) -> String {
        let digest: String = media.digest.chars().take(16).collect();
        format!("pm-media-{}-{digest}.iso", media.name)
    }

    /// A machine's own disk: a layer holding only what it has written.
    #[must_use]
    pub fn disk(machine: &str) -> String {
        format!("pm-machine-{machine}.qcow2")
    }
}
