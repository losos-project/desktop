//! What a run did, and the last one's report as Settings reads it.

use serde::{Deserialize, Serialize};

/// How many failures a report names; the rest are counted.
pub const NAMED_FAILURES: usize = 20;

/// How a run ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// It went through; some files may still have been refused.
    #[default]
    Done,
    /// It stopped partway.
    Failed,
    /// It could not reach the box, so did nothing.
    Skipped,
}

/// What a run did, `last.json`'s `last`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    /// When it started and finished, in seconds since the epoch.
    pub started: u64,
    /// See `started`.
    pub finished: u64,
    /// The box it was for.
    #[serde(rename = "box")]
    pub box_name: String,
    /// The LosOS boxes machine it went through, or empty.
    pub machine: String,
    /// How it ended.
    pub outcome: Outcome,
    /// Why it failed or was skipped.
    pub message: String,
    /// Files uploaded to LosOS cloud, and their bytes.
    pub uploaded: u64,
    /// See `uploaded`.
    pub bytes: u64,
    /// Files and folders deleted from LosOS cloud.
    pub deleted: u64,
    /// Files already up to date.
    pub unchanged: u64,
    /// Files that could not be uploaded or read.
    pub failed: u64,
    /// The first of those, each with why.
    pub failures: Vec<String>,
    /// Repositories pushed to LosOS Repos.
    pub repos: u64,
    /// Config files in LosOS Repos' configs repository after the run, or 0
    /// when they went to LosOS cloud with the rest.
    pub configs: u64,
    /// Whether the run committed a change to them.
    pub configs_changed: bool,
    /// Repositories that could not be, each with why.
    pub repo_failures: Vec<String>,
}

impl Report {
    pub(super) fn fail_file(&mut self, what: String) {
        self.failed += 1;
        if self.failures.len() < NAMED_FAILURES {
            self.failures.push(what);
        }
    }
}

/// The last run, and when one last finished: `last.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    /// The last run's report.
    pub last: Option<Report>,
    /// When the last run that went through finished.
    pub last_done: u64,
}
