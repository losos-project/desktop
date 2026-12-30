//! The person's own systemd units.

use crate::{system::System, tool::Tool};

/// What one of a system's units is doing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Idle,
    Active,
    Failed,
}

/// One of a system's units (apple-systems.nix).
#[derive(Clone, Copy, Debug)]
pub enum Unit {
    /// Downloads and unpacks it.
    Setup,
    /// Is the system while it runs.
    System,
}

impl Unit {
    fn name(self, system: System) -> String {
        let key = system.key();
        match self {
            Self::Setup => format!("apple-system-setup@{key}.service"),
            Self::System => format!("apple-system@{key}.service"),
        }
    }

    pub fn state(self, system: System) -> State {
        let name = self.name(system);
        let show = ["--user", "show", "--value", "--property=ActiveState", &name];
        match Tool::new("systemctl", show)
            .read()
            .as_deref()
            .map(str::trim)
        {
            Some("active" | "activating" | "deactivating" | "reloading") => State::Active,
            Some("failed") => State::Failed,
            _ => State::Idle,
        }
    }

    /// Starts it, also when it failed before, without waiting for it.
    pub fn start(self, system: System) -> Result<(), String> {
        let name = self.name(system);
        // Only a unit that failed has something to reset.
        let _ = Tool::new("systemctl", ["--user", "reset-failed", &name]).run();
        Tool::new("systemctl", ["--user", "--no-block", "start", &name]).run()
    }

    /// Stops it, and waits until it is over.
    pub fn stop(self, system: System) -> Result<(), String> {
        Tool::new("systemctl", ["--user", "stop", &self.name(system)]).run()
    }
}
