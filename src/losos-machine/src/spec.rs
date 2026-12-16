//! What a machine to make is.

use crate::{Label, Media, System, Template};

/// What a machine's disk starts as.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Source {
    /// A copy-on-write layer over a template, ready to boot.
    Template(Template),
    /// Empty, with CDs to install `system` from: the machine boots the first
    /// once its disk has nothing to boot, and keeps them all.
    Installer { system: System, media: Vec<Media> },
}

/// A machine to make.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Spec {
    pub name: String,
    pub label: Label,
    pub source: Source,
    /// The size of its disk, in bytes; never less than a template's.
    pub disk_size: u64,
    pub memory_mib: u64,
    pub cpus: u32,
    /// Whether the host has KVM.
    pub kvm: bool,
    /// The host's architecture, as Rust spells it.
    pub arch: String,
    /// The host's first GPU render node, if it has a GPU.
    pub render_node: Option<String>,
}

impl Source {
    /// The system the machine runs, when it installs one itself.
    #[must_use]
    pub fn system(&self) -> Option<System> {
        match self {
            Self::Template(_) => None,
            Self::Installer { system, .. } => Some(*system),
        }
    }

    /// Whether this is a Windows installer: a screen, a TPM, no vsock.
    #[must_use]
    pub fn is_windows(&self) -> bool {
        self.system() == Some(System::Windows)
    }
}
