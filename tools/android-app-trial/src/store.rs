//! The results as the Store reads them: one small file for all apps, in
//! tools/app-trial's format.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::result::{Outcome, Trial};

/// What the Store says of one version of an app.
#[derive(Debug, Eq, PartialEq, Serialize)]
struct Said<'a> {
    version: &'a str,
    works: bool,
    #[serde(skip_serializing_if = "str::is_empty")]
    why: &'static str,
}

/// By `SOURCE/ID`: two stores can have different builds of one app. What
/// could not be tried is left out, as nothing is known of it.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Store<'a> {
    platform: &'static str,
    apps: BTreeMap<&'a str, Said<'a>>,
}

impl<'a> Store<'a> {
    pub fn of(trials: &'a [Trial]) -> Self {
        let known = trials.iter().filter_map(|trial| {
            let why = match trial.outcome() {
                Outcome::Untested => return None,
                Outcome::Opened => "",
                failed => failed.words(),
            };
            let said = Said {
                version: &trial.version,
                works: why.is_empty(),
                why,
            };
            (!trial.version.is_empty()).then_some((trial.app.as_str(), said))
        });
        Self {
            platform: "android",
            apps: known.collect(),
        }
    }
}
