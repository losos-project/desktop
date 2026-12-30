//! The person's own systemd units.

use app_support_common::unit as common;

pub use app_support_common::unit::State;

use crate::system::System;

/// One of a system's units (linux-systems.nix).
#[derive(Clone, Copy, Debug)]
pub enum Unit {
    /// Downloads it and waits until its apps can be opened.
    Setup,
    /// Is the machine while it is on.
    System,
}

impl Unit {
    pub fn name(self, system: System) -> String {
        let key = system.key();
        match self {
            Self::Setup => format!("linux-system-setup@{key}.service"),
            Self::System => format!("linux-system@{key}.service"),
        }
    }

    pub fn state(self, system: System) -> State {
        common::Unit::named(self.name(system)).state()
    }

    /// Starts it, also when it failed before, without waiting for it.
    pub fn start(self, system: System) -> Result<(), String> {
        common::Unit::named(self.name(system)).start()
    }

    /// Stops it, and waits until it is over.
    pub fn stop(self, system: System) -> Result<(), String> {
        common::Unit::named(self.name(system)).stop()
    }
}
