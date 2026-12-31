//! The person's own systemd units.

use app_support_common::unit as common;

pub use app_support_common::unit::State;

use crate::system::System;

/// One of a system's units (apple-systems.nix).
#[derive(Clone, Copy, Debug)]
pub enum Unit {
    /// Downloads and unpacks it.
    Setup,
    /// Is the system while it runs.
    System,
}

impl Unit {
    fn of(self, system: System) -> common::Unit {
        let key = system.key();
        common::Unit::named(match self {
            Self::Setup => format!("apple-system-setup@{key}.service"),
            Self::System => format!("apple-system@{key}.service"),
        })
    }

    pub fn state(self, system: System) -> State {
        self.of(system).state()
    }

    /// Starts it, also when it failed before, without waiting for it.
    pub fn start(self, system: System) -> Result<(), String> {
        self.of(system).start()
    }

    /// Stops it, and waits until it is over.
    pub fn stop(self, system: System) -> Result<(), String> {
        self.of(system).stop()
    }
}
