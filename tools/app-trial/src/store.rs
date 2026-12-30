//! The results as the Store reads them: one small file for all apps.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    result::{Trial, Verdict},
    seen::Outcome,
};

/// What the Store says of one version of an app.
#[derive(Debug, Eq, PartialEq, Serialize)]
struct Said<'a> {
    version: &'a str,
    works: bool,
    #[serde(skip_serializing_if = "str::is_empty")]
    why: &'static str,
}

/// By app. One that opens nowhere here is left out, as nothing is known of
/// it, and so is one whose version Flathub doesn't say. Other platforms' apps
/// have a file like this of their own.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Store<'a> {
    platform: &'static str,
    apps: BTreeMap<&'a str, Said<'a>>,
}

impl<'a> Store<'a> {
    pub fn of(trials: &'a [Trial]) -> Self {
        let said = trials.iter().filter_map(|trial| {
            // The words are checked by losos-flatpak-app-results.
            let (works, why) = match (trial.verdict(), trial.first()) {
                (Verdict::Works, _) => (true, ""),
                (
                    Verdict::Ours(_),
                    came @ (Outcome::Empty | Outcome::NoWindow | Outcome::Ended),
                ) => (false, came.words()),
                _ => return None,
            };
            let version = trial.app().version();
            let said = Said {
                version,
                works,
                why,
            };
            (!version.is_empty()).then_some((trial.app().id(), said))
        });
        Self {
            platform: "linux",
            apps: said.collect(),
        }
    }
}

#[cfg(test)]
mod tests;
