//! The report: the checks LosOS and LosOS Desktop share
//! (losos-project/common's `losos-security-checks`), run on one tree. They
//! are the OS-level half of what fwupd's Host Security ID says about the
//! firmware, in fwupd's attribute shape (see `attr.rs`).

use losos_security_checks::{Assessment, Policy, Root};

use crate::attr::Attr;

/// What every check found on one machine.
pub struct Report(Assessment);

impl Report {
    /// Checks the tree at `root`: `/`, or a fixture in its place. This OS
    /// expects every protection.
    #[must_use]
    pub fn of(root: &str) -> Self {
        // Where the unit leaves the values that the kernel shows only to a
        // capability this service does without (nixos/modules/services.nix).
        let root = Root::new(root).with_copies("/run/losos-security");
        Self(Assessment::run(&root, &Policy::required()))
    }

    /// The checks, in the order they are shown.
    #[must_use]
    pub fn attrs(&self) -> Vec<Attr> {
        self.0.outcomes().iter().map(Attr::of).collect()
    }

    /// The weakest link, in fwupd's terms: the highest level at which, and
    /// below which, every check passed.
    #[must_use]
    pub fn overall_level(&self) -> u8 {
        self.0.overall_level()
    }
}
