//! The person's own systemd units.

use crate::tool::Tool;

/// What a unit is doing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Idle,
    Active,
    Failed,
}

/// A unit of whoever runs this.
#[derive(Clone, Debug)]
pub struct Unit(String);

impl Unit {
    #[must_use]
    pub const fn named(name: String) -> Self {
        Self(name)
    }

    #[must_use]
    pub fn state(&self) -> State {
        let show = [
            "--user",
            "show",
            "--value",
            "--property=ActiveState",
            &self.0,
        ];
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
    ///
    /// # Errors
    /// If systemd refuses.
    pub fn start(&self) -> Result<(), String> {
        // Only a unit that failed has something to reset.
        let _ = Tool::new("systemctl", ["--user", "reset-failed", &self.0]).run();
        Tool::new("systemctl", ["--user", "--no-block", "start", &self.0]).run()
    }

    /// Stops it, and waits until it is over.
    ///
    /// # Errors
    /// If systemd refuses.
    pub fn stop(&self) -> Result<(), String> {
        Tool::new("systemctl", ["--user", "stop", &self.0]).run()
    }
}
