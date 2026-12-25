//! When the timer's run should back up.

use super::History;
use crate::config::{self, Config};

/// An hour, the unit the time between backups is set in.
pub const HOUR: u64 = 60 * 60;

/// Whether the timer's run should back up now: when the last backup that
/// went through is `every_hours` old. A value out of range, from a file
/// edited by hand, counts as the nearest one allowed.
#[must_use]
pub fn due(config: &Config, history: &History, now: u64) -> bool {
    let every = u64::from(config.every_hours.clamp(1, config::MAX_HOURS)) * HOUR;
    // Ten minutes early, so a run does not slip by the timer's own hour
    // each time.
    config.enabled && config.ready() && now + 600 >= history.last_done + every
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Account;

    #[test]
    fn is_due_a_day_after_the_last_backup_by_default() {
        let mut config = Config {
            box_name: "mattbox.local".into(),
            enabled: true,
            git: Some(Account::default()),
            ..Config::default()
        };
        let mut history = History::default();
        assert!(due(&config, &history, 1_000_000));
        history.last_done = 1_000_000;
        assert!(!due(&config, &history, 1_000_000 + 3600));
        assert!(due(&config, &history, 1_000_000 + 24 * HOUR - 300));
        assert!(due(&config, &history, 1_000_000 + 5 * 24 * HOUR));
        config.enabled = false;
        assert!(!due(&config, &history, 1_000_000 + 5 * 24 * HOUR));
    }

    #[test]
    fn is_due_as_often_as_set() {
        let mut config = Config {
            box_name: "mattbox.local".into(),
            enabled: true,
            git: Some(Account::default()),
            every_hours: 6,
            ..Config::default()
        };
        let history = History {
            last_done: 1_000_000,
            ..History::default()
        };
        assert!(!due(&config, &history, 1_000_000 + 5 * HOUR));
        assert!(due(&config, &history, 1_000_000 + 6 * HOUR - 300));
        // A file edited to 0 means hourly, not every run.
        config.every_hours = 0;
        assert!(!due(&config, &history, 1_000_000 + 600));
        assert!(due(&config, &history, 1_000_000 + HOUR));
    }
}
