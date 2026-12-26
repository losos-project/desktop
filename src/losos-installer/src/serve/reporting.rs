//! Writing up a failed install, and sending the report.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use serde_json::json;

use super::messages::report_failed;
use super::{Session, report_event, report_target};
use crate::report::{self, Progress};

impl Session<'_> {
    /// Writes up the last failure for derisk to show.
    pub(super) fn write_report(&mut self) {
        let last = self.failure.lock().expect("never poisoned").clone();
        match (report_target(self.config), last) {
            (None, _) => {
                let _ = self
                    .events
                    .send(report_failed("This installer does not report problems."));
            }
            (_, None) => {
                let _ = self
                    .events
                    .send(report_failed("There is no failed install to report."));
            }
            (Some(target), Some(last)) => {
                // The ISO's version is its os-release's: the backend
                // is told one only when it installs that exact release.
                let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
                let version = report::OsRelease(&os_release)
                    .version()
                    .or_else(|| self.config.release_version.clone())
                    .unwrap_or_else(|| "unknown version".to_owned());
                let release = format!("{version}, {}", std::env::consts::ARCH);
                let system = report::this_system(release);
                let built = report::build(&last, &system, &report::journal());
                let _ = self.events.send(report_event(&target, &built));
                self.written = Some(built);
            }
        }
    }

    /// Signs in to GitHub and files the report as written, with `note`.
    pub(super) fn send_report(&mut self, note: String) {
        let (Some(target), Some(built)) = (report_target(self.config), self.written.clone()) else {
            let _ = self
                .events
                .send(report_failed("Write the report before sending it."));
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let events = self.events.clone();
        let scratch = self.config.work.join("report");
        let stop = Arc::clone(&cancel);
        let thread = thread::spawn(move || {
            let tell = |progress| {
                let _ = events.send(match progress {
                    Progress::SignIn { uri, code, .. } => {
                        json!({"event": "report_sign_in", "uri": uri, "code": code})
                    }
                    Progress::Sent { url, existing } => {
                        json!({"event": "reported", "url": url, "existing": existing})
                    }
                });
            };
            let body = built.with_note(report::NOTE_HEADING, &note);
            if let Err(e) = report::send(&target, &built, &body, &scratch, &stop, tell) {
                let _ = events.send(report_failed(e));
            }
        });
        self.sending = Some((thread, cancel));
    }

    /// Stops waiting for the sign-in code.
    pub(super) fn cancel_report(&self) {
        if let Some((_, cancel)) = &self.sending {
            cancel.store(true, Ordering::Release);
        }
    }
}
