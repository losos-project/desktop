//! Notifications: most of the time nobody sees what this program prints.

use std::process::{Command, Stdio};

/// What a notification says.
#[derive(Clone, Copy, Debug)]
pub struct Notice<'a> {
    title: &'a str,
    text: &'a str,
}

impl<'a> Notice<'a> {
    pub const fn new(title: &'a str, text: &'a str) -> Self {
        Self { title, text }
    }

    pub fn show(self) {
        let shown = Command::new("notify-send")
            .args(["--app-name=Router", "--icon=system-file-manager", "--"])
            .args([self.title, self.text])
            .stdin(Stdio::null())
            .status();
        if !shown.is_ok_and(|status| status.success()) {
            eprintln!("losos-router: {}: {}", self.title, self.text);
        }
    }
}
