//! What a person's backups are set to, and where it is kept.
//!
//! All of it is in their home, which systemd-homed keeps encrypted while
//! they are signed out: `$XDG_CONFIG_HOME/losos-backup` holds the settings,
//! the box's pinned certificate and the two secrets the runs sign in with,
//! and `$XDG_STATE_HOME/losos-backup` holds what was uploaded, the names
//! repositories got and the last run's report. Neither directory is backed
//! up (walk/excluded.rs).
//!
//! The secrets are a LosOS cloud app password and a LosOS Repos access token,
//! each made for this computer when the person signs in on the Backups page
//! and revocable on the box on its own. They are in a file readable by the
//! person alone, not in the Secret Service like `losos`'s keys: the timer
//! runs with nobody at the screen, and a locked keyring would ask for its
//! password in a window then.

use serde::{Deserialize, Serialize};

mod json;
mod paths;

pub use json::{load, save};
pub use paths::Paths;

/// One of the box's two accounts, as signed in to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// The name signed in with, which every request authenticates as.
    pub login: String,
    /// The account's own name, which its paths use: in Nextcloud the user
    /// ID, which can differ from the login (an e-mail address, say), in
    /// Forgejo the user name with its case.
    pub user: String,
}

/// How many hours apart backups run unless the person picks otherwise.
pub const EVERY_HOURS: u32 = 24;

/// The longest a person can set between backups: a week.
pub const MAX_HOURS: u32 = 7 * 24;

/// The settings, `config.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The box, by the name it announces (`mattbox.local`); empty until one
    /// is chosen.
    #[serde(rename = "box")]
    pub box_name: String,
    /// The box certificate's SHA-256 fingerprint, as the box's wizard shows
    /// it, kept to show beside the box.
    pub fingerprint: String,
    /// Whether the timer backs up. Off until the person turns it on.
    pub enabled: bool,
    /// The LosOS cloud account files go to.
    pub cloud: Option<Account>,
    /// The LosOS Repos account repositories go to.
    pub git: Option<Account>,
    /// Hours from one backup that went through to the next, from 1 to
    /// [`MAX_HOURS`]. The timer asks every hour, so an hour is the finest.
    pub every_hours: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            box_name: String::new(),
            fingerprint: String::new(),
            enabled: false,
            cloud: None,
            git: None,
            every_hours: EVERY_HOURS,
        }
    }
}

impl Config {
    /// Whether a run has somewhere to go: a box, and at least one of its
    /// accounts signed in to.
    #[must_use]
    pub fn ready(&self) -> bool {
        !self.box_name.is_empty() && (self.cloud.is_some() || self.git.is_some())
    }
}

/// The secrets, `secrets.json`, readable by the person alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Secrets {
    /// The LosOS cloud app password.
    pub cloud: Option<String>,
    /// The LosOS Repos access token.
    pub git: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_ready_with_a_box_and_an_account() {
        let mut config = Config::default();
        assert!(!config.ready());
        config.box_name = "mattbox.local".into();
        assert!(!config.ready());
        config.git = Some(Account::default());
        assert!(config.ready());
    }
}
