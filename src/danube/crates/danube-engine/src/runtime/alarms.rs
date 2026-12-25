//! chrome.alarms: a timer for each, set again when it repeats.

use std::time::Duration;

use serde_json::{json, Value};

use super::{now_ms, with, Runtime};
use crate::try_with;

pub(super) struct Alarm {
    scheduled: f64,
    period: Option<f64>,
    pub(super) source: u32,
}

/// The milliseconds from now to `when`: 0 once it has passed, and at most as
/// many as a timer takes.
fn until(when: f64) -> u32 {
    let seconds = (when - now_ms()).max(0.0) / 1000.0;
    Duration::try_from_secs_f64(seconds)
        .ok()
        .and_then(|left| u32::try_from(left.as_millis()).ok())
        .unwrap_or(u32::MAX)
}

impl Runtime {
    pub(super) fn create_alarm(&mut self, ext: &str, name: &str, when: f64, period: Option<f64>) {
        let key = (ext.to_owned(), name.to_owned());
        if let Some(old) = self.alarms.remove(&key) {
            danube_webkit::source_remove(old.source);
        }
        let (ext2, name2) = key.clone();
        let source = danube_webkit::timeout_add(until(when), move || {
            let (ext, name) = (ext2.clone(), name2.clone());
            try_with(|e| with(e, |rt, _| rt.alarm_fired(&ext, &name)));
            false
        });
        self.alarms.insert(
            key,
            Alarm {
                scheduled: when,
                period,
                source,
            },
        );
    }

    fn alarm_fired(&mut self, ext: &str, name: &str) {
        let key = (ext.to_owned(), name.to_owned());
        let Some(alarm) = self.alarms.remove(&key) else {
            return;
        };
        let info = alarm_json(name, &alarm);
        if let Some(period) = alarm.period {
            self.create_alarm(ext, name, now_ms() + period * 60_000.0, Some(period));
        }
        self.fire(ext, "alarms", "onAlarm", json!([info]), false);
    }
}

pub(super) fn alarm_json(name: &str, alarm: &Alarm) -> Value {
    let mut v = json!({"name": name, "scheduledTime": alarm.scheduled});
    if let Some(period) = alarm.period {
        v["periodInMinutes"] = json!(period);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_is_never_negative_nor_too_long() {
        assert_eq!(until(0.0), 0);
        assert_eq!(until(f64::MAX), u32::MAX);
        let minute = until(now_ms() + 60_000.0);
        assert!((59_000..=60_000).contains(&minute), "{minute}");
    }
}
