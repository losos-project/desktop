//! What the Backups page shows.

use std::fs;

use serde::{Deserialize, Serialize};

use super::{History, Report};
use crate::{
    boxes,
    config::{self, Paths},
};

/// What the Backups page shows: `losos-backup status`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    /// The box chosen, or empty.
    #[serde(rename = "box")]
    pub box_name: String,
    /// Its certificate's fingerprint.
    pub fingerprint: String,
    /// Whether the timer backs up.
    pub enabled: bool,
    /// Hours between backups.
    pub every_hours: u32,
    /// The LosOS cloud account signed in to, by login.
    pub cloud: Option<String>,
    /// The LosOS Repos account signed in to, by login.
    pub git: Option<String>,
    /// Whether a run is going now.
    pub running: bool,
    /// The last run.
    pub last: Option<Report>,
    /// When the last run that went through finished, or 0.
    pub last_done: u64,
    /// Whether this computer reaches boxes through a LosOS boxes machine.
    pub routed: bool,
    /// The LosOS boxes machines it has.
    pub machines: Vec<String>,
    /// The boxes it can choose from now.
    pub boxes: Vec<String>,
}

/// The status, as far as it can be read.
#[must_use]
pub fn status(paths: &Paths) -> Status {
    let config = paths.load_config().unwrap_or_default();
    let history: History = config::load(&paths.report_file()).unwrap_or_default();
    let running = fs::File::open(paths.lock_file()).is_ok_and(|lock| lock.try_lock().is_err());
    let hosts = boxes::hosts_dir();
    let routed = boxes::routed(&hosts).is_some();
    Status {
        box_name: config.box_name,
        fingerprint: config.fingerprint,
        enabled: config.enabled,
        every_hours: config.every_hours,
        cloud: config.cloud.map(|a| a.login),
        git: config.git.map(|a| a.login),
        running,
        last: history.last,
        last_done: history.last_done,
        routed,
        machines: if routed {
            boxes::machines().into_iter().map(|m| m.name).collect()
        } else {
            Vec::new()
        },
        boxes: boxes::offered(&hosts),
    }
}
