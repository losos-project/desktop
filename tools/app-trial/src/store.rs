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
            let (works, why) = match (&trial.verdict, trial.first()) {
                (Verdict::Works, _) => (true, ""),
                (
                    Verdict::Ours(_),
                    came @ (Outcome::Empty | Outcome::NoWindow | Outcome::Ended),
                ) => (false, came.words()),
                _ => return None,
            };
            let version = trial.app.version.as_str();
            let said = Said {
                version,
                works,
                why,
            };
            (!version.is_empty()).then_some((trial.app.id.as_str(), said))
        });
        Self {
            platform: "linux",
            apps: said.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A result whose one opening came to `came`.
    fn trial(id: &str, version: &str, verdict: &str, came: &str) -> Trial {
        let app = format!(
            r#"{{"id": "{id}", "version": "{version}", "commit": "", "runtime": "", "megabytes": 0}}"#
        );
        let opening = format!(
            r#"{{"way": "ours", "seconds": 1, "outcome": "{came}", "windows": [], "said": []}}"#
        );
        let json = format!(
            r#"{{"app": {app}, "verdict": {verdict}, "wavers": false,
                "install_seconds": 1, "openings": [{opening}]}}"#
        );
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn it_has_only_what_is_known() {
        let trials = [
            trial("a", "1", r#"{"is": "works"}"#, "opened"),
            trial("b", "2", r#"{"is": "ours", "of": ["allocator"]}"#, "ended"),
            trial("c", "3", r#"{"is": "untested"}"#, "ended"),
            trial("d", "", r#"{"is": "works"}"#, "opened"),
            trial("e", "5", r#"{"is": "ours", "of": []}"#, "broken"),
        ];
        let store = serde_json::to_string(&Store::of(&trials)).unwrap();
        assert_eq!(
            store,
            r#"{"platform":"linux","apps":{"a":{"version":"1","works":true},"b":{"version":"2","works":false,"why":"closes by itself"}}}"#
        );
    }
}
