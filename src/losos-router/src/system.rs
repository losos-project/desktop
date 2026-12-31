//! The systems whose files and apps there are.

use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

use serde::Deserialize;

use crate::places::Places;

/// A system that runs on this PC beside LosOS.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum System {
    Windows,
    Macos,
    MacosArm64,
    Android,
    Ubuntu,
    Fedora,
    Ios,
    Ipados,
    Tvos,
    Watchos,
    Homeview,
}

/// What a system's `status` prints, as far as it matters here.
#[derive(Deserialize)]
struct Status {
    state: String,
}

impl System {
    pub const fn all() -> [Self; 11] {
        [
            Self::Windows,
            Self::Macos,
            Self::MacosArm64,
            Self::Android,
            Self::Ubuntu,
            Self::Fedora,
            Self::Ios,
            Self::Ipados,
            Self::Tvos,
            Self::Watchos,
            Self::Homeview,
        ]
    }

    /// Its name to programs, and what the ids of its apps start with.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Macos => "macos",
            Self::MacosArm64 => "macos-arm64",
            Self::Android => "android",
            Self::Ubuntu => "ubuntu",
            Self::Fedora => "fedora",
            Self::Ios => "ios",
            Self::Ipados => "ipados",
            Self::Tvos => "tvos",
            Self::Watchos => "watchos",
            Self::Homeview => "homeview",
        }
    }

    /// Its name to people.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Macos => "macOS",
            Self::MacosArm64 => "macOS 27",
            Self::Android => "Android",
            Self::Ubuntu => "Ubuntu",
            Self::Fedora => "Fedora",
            Self::Ios => "iOS",
            Self::Ipados => "iPadOS",
            Self::Tvos => "tvOS",
            Self::Watchos => "watchOS",
            Self::Homeview => "HomeView",
        }
    }

    /// `PureDarwin` is what macOS' command runs on a PC that is no Mac.
    pub fn named(key: &str) -> Option<Self> {
        let key = if key == "puredarwin" { "macos" } else { key };
        Self::all().into_iter().find(|system| system.key() == key)
    }

    /// The program that runs it.
    pub fn command(self) -> String {
        format!("{}-app-support", self.key())
    }

    /// The folder in the person's home that is the system's own disk, for one
    /// that keeps its files so. The others' are inside their machines.
    pub fn folder(self, places: &Places) -> Option<PathBuf> {
        let is_plain = matches!(
            self,
            Self::MacosArm64
                | Self::Ios
                | Self::Ipados
                | Self::Tvos
                | Self::Watchos
                | Self::Homeview
        );
        is_plain.then(|| places.own_data().join(self.command()).join("root"))
    }

    /// Whether the person set it up.
    pub fn is_there(self, places: &Places) -> bool {
        if let Some(folder) = self.folder(places) {
            return folder.join("private/var").is_dir();
        }
        self.state()
            .is_some_and(|state| matches!(state.as_str(), "off" | "starting" | "running"))
    }

    /// Whether it is on and awake.
    pub fn is_running(self) -> bool {
        self.state().is_some_and(|state| state == "running")
    }

    fn state(self) -> Option<String> {
        let said = Command::new(self.command())
            .arg("status")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let status = serde_json::from_slice::<Status>(&said.stdout).ok()?;
        Some(status.state)
    }

    /// Whether its programs see the person's home, and as what.
    pub const fn home_there(self) -> Option<&'static str> {
        match self {
            Self::Windows => Some(r"\\host.lan\Data"),
            _ => None,
        }
    }

    /// Whether the command that opens an app stays until the app ends.
    pub const fn waits_for_apps(self) -> bool {
        matches!(self, Self::Ubuntu | Self::Fedora)
    }
}
