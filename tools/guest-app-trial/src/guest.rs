//! What differs between the systems that this runs in.

mod mac;
mod run;
mod windows;

use app_trial::Failure;

/// A window that isn't the system's own, on its screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Own {
    process: u32,
    title: String,
}

impl Own {
    /// A line with the process, a tab and the title, if it has one.
    fn read(line: &str) -> Option<Self> {
        let line = line.trim_end();
        let (process, title) = line.split_once('\t').unwrap_or((line, ""));
        Some(Self {
            process: process.parse().ok()?,
            title: title.to_owned(),
        })
    }

    pub fn process(&self) -> u32 {
        self.process
    }

    pub fn title(&self) -> &str {
        &self.title
    }
}

pub trait Guest {
    fn name(&self) -> &'static str;

    /// An app that every such system has.
    fn known(&self) -> &'static str;

    /// Installs a package from the list that LosOS's Store has for the
    /// system, and says which version.
    fn install(&self, package: &str) -> Result<String, Failure>;

    /// Opens an app without LosOS.
    fn open(&self, id: &str, name: &str) -> Result<(), Failure>;

    /// The windows on the system's screen.
    fn windows(&self) -> Result<Vec<Own>, Failure>;

    /// Ends the program with this window.
    fn end(&self, window: &Own);

    /// Whether the app that the server names is a part of the system.
    fn is_systems(&self, app: &str) -> bool;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Windows,
    Mac,
}

impl System {
    pub fn here() -> Result<Self, Failure> {
        match std::env::consts::OS {
            "windows" => Ok(Self::Windows),
            "macos" => Ok(Self::Mac),
            other => Err(format!("this opens the apps of Windows or macOS, not {other}'s").into()),
        }
    }

    pub fn guest(self) -> Box<dyn Guest> {
        match self {
            Self::Windows => Box::new(windows::Windows),
            Self::Mac => Box::new(mac::Mac),
        }
    }
}

#[cfg(test)]
mod tests;
