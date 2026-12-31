//! What an app's openings came to.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It drew a window, which stayed.
    Opened,
    /// Its window stayed empty.
    Empty,
    /// It ran on without a window.
    NoWindow,
    /// It ended by itself.
    Ended,
    /// Android refused to install it.
    Refused,
    /// It could not be downloaded or has no icon, so nothing is known.
    Untested,
}

impl Outcome {
    /// The words tools/app-trial has for these too, which the Store shows
    /// and losos-flatpak-app-results checks.
    pub const fn words(self) -> &'static str {
        match self {
            Self::Opened => "opens",
            Self::Empty => "shows an empty window",
            Self::NoWindow => "shows no window",
            Self::Ended => "closes by itself",
            Self::Refused => "doesn't install",
            Self::Untested => "was not tried",
        }
    }
}

/// One opening of an app.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Opening {
    outcome: Outcome,
    seconds: u64,
    said: Vec<String>,
}

impl Opening {
    /// `said` is what the phone's log says of it, or the install's error.
    pub fn new(outcome: Outcome, seconds: u64, said: Vec<String>) -> Self {
        Self {
            outcome,
            seconds,
            said,
        }
    }

    /// It came to none.
    pub fn not(outcome: Outcome, why: String) -> Self {
        Self::new(outcome, 0, vec![why])
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Trial {
    app: String,
    package: String,
    version: String,
    install_seconds: u64,
    openings: Vec<Opening>,
}

impl Trial {
    /// Of `SOURCE/ID`, as the Store has it.
    pub fn new(app: &str) -> Self {
        Self {
            app: app.to_owned(),
            ..Self::default()
        }
    }

    pub fn install_took(&mut self, seconds: u64) {
        self.install_seconds = seconds;
    }

    pub fn is_version(&mut self, version: String) {
        self.version = version;
    }

    pub fn is_package(&mut self, package: String) {
        self.package = package;
    }

    /// Adds an opening, and says whether the app opened.
    pub fn came_to(&mut self, opening: Opening) -> bool {
        let opened = opening.outcome == Outcome::Opened;
        self.openings.push(opening);
        opened
    }

    pub fn app(&self) -> &str {
        &self.app
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// The first thing said of the last opening.
    pub fn said(&self) -> &str {
        self.logged().first().map_or("", String::as_str)
    }

    /// Everything said of the last opening.
    pub fn logged(&self) -> &[String] {
        self.openings.last().map_or(&[], |last| &last.said)
    }

    /// One that nothing is known of, and why.
    pub fn untried(app: &str, why: String) -> Self {
        Self {
            openings: vec![Opening::not(Outcome::Untested, why)],
            ..Self::new(app)
        }
    }

    /// The best of its openings: one that works once can work.
    pub fn outcome(&self) -> Outcome {
        let outcomes = self.openings.iter().map(|opening| opening.outcome);
        outcomes.min().unwrap_or(Outcome::Untested)
    }

    /// It didn't open every time.
    pub fn wavers(&self) -> bool {
        self.outcome() == Outcome::Opened && self.openings.len() > 1
    }
}

#[cfg(test)]
mod tests;
