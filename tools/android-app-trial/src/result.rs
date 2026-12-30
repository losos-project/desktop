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
    pub outcome: Outcome,
    pub seconds: u64,
    /// What the phone's log says of it, or the install's error.
    pub said: Vec<String>,
}

impl Opening {
    /// It came to none.
    pub fn not(outcome: Outcome, why: String) -> Self {
        Self {
            outcome,
            seconds: 0,
            said: vec![why],
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Trial {
    /// `SOURCE/ID`, as the Store has it.
    pub app: String,
    pub package: String,
    pub version: String,
    pub install_seconds: u64,
    pub openings: Vec<Opening>,
}

impl Trial {
    pub fn new(app: &str) -> Self {
        Self {
            app: app.to_owned(),
            ..Self::default()
        }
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
mod tests {
    use super::*;

    #[test]
    fn an_app_the_pixel_stopped_under_is_not_known() {
        let trial = Trial::untried("fdroid/org.example", "the Pixel stopped".to_owned());
        assert_eq!(trial.outcome(), Outcome::Untested);
        assert!(!trial.wavers());
    }
}
