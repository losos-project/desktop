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
    pub app: App,
    pub verdict: Verdict,
    /// It didn't open every time that way.
    pub wavers: bool,
    pub install_seconds: u64,
    pub openings: Vec<Opening>,
}

impl Trial {
    pub fn seen(&self, way: Way) -> impl Iterator<Item = &Opening> {
        self.openings
            .iter()
            .filter(move |opening| opening.way == way)
    }

    /// What was wrong as LosOS opened it, in words a person reads.
    pub fn trouble(&self) -> &'static str {
        let first = self.seen(Way::Ours).next();
        first
            .map_or(Outcome::Broken, |opening| opening.seen.outcome)
            .words()
    }

    pub fn seconds(&self) -> u64 {
        self.openings.iter().map(|opening| opening.seconds).sum()
    }
}
