//! What an app's openings say together.

use serde::{Deserialize, Serialize};

use crate::{
    app::App,
    seen::{Opening, Outcome},
    way::{Part, Way},
};

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case", tag = "is", content = "of")]
pub enum Verdict {
    /// It opened as LosOS opens it.
    Works,
    /// Only stock Flatpak opened it. It also opens without each of these.
    Ours(Vec<Part>),
    /// It opens nowhere here, so nothing is known. It may need an account,
    /// a graphics card or a device.
    Untested,
    /// It could not be installed.
    NotInstalled(String),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Trial {
    app: App,
    verdict: Verdict,
    /// It didn't open every time that way.
    wavers: bool,
    install_seconds: u64,
    openings: Vec<Opening>,
}

impl Trial {
    #[must_use]
    pub fn of(app: App, verdict: Verdict, install_seconds: u64, openings: Vec<Opening>) -> Self {
        let first = openings.first().is_some_and(|first| first.seen().opened());
        Self {
            wavers: !first && verdict == Verdict::Works,
            app,
            verdict,
            install_seconds,
            openings,
        }
    }

    #[must_use]
    pub fn app(&self) -> &App {
        &self.app
    }

    #[must_use]
    pub fn verdict(&self) -> &Verdict {
        &self.verdict
    }

    #[must_use]
    pub fn wavers(&self) -> bool {
        self.wavers
    }

    #[must_use]
    pub fn install_seconds(&self) -> u64 {
        self.install_seconds
    }

    #[must_use]
    pub fn openings(&self) -> usize {
        self.openings.len()
    }

    /// Whether it opened in any way, also only on stock Flatpak.
    #[must_use]
    pub fn opened(&self) -> bool {
        self.openings.iter().any(|opening| opening.seen().opened())
    }

    pub fn seen(&self, way: Way) -> impl Iterator<Item = &Opening> {
        self.openings
            .iter()
            .filter(move |opening| opening.way() == way)
    }

    /// What came of it the first time LosOS opened it.
    #[must_use]
    pub fn first(&self) -> Outcome {
        let first = self.seen(Way::Ours).next();
        first.map_or(Outcome::Broken, |opening| opening.seen().outcome())
    }

    pub fn seconds(&self) -> u64 {
        self.openings.iter().map(Opening::seconds).sum()
    }
}

#[cfg(test)]
mod tests;
