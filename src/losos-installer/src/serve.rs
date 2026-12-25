//! The installer's backend: what `derisk installer` on the ISO talks to.
//!
//! derisk draws the installer and joins networks itself; this answers its
//! requests in derisk's JSON-lines protocol (derisk's `src/install.rs`), one
//! object per line, requests on stdin and events on stdout:
//!
//! - it says `hello` first, with the system's name, the channel it installs
//!   from and, when a release disk is mounted, `release`, its directory, which
//!   is installed from instead, so no network is needed; `hello` is said
//!   again before a `disks` answer whenever that changed;
//! - `disks` lists the disks [`crate::disks`] offers, the ISO's own and the
//!   release disk left out;
//! - `install` runs [`crate::install`] on the `disk` named, and on `more` of
//!   them where `hello` says `several_disks`, reporting `steps`,
//!   then a `step` and `line`s as it goes, and ends with `installed` or
//!   `failed`. With a `pin`, root is encrypted and the TPM asks for that PIN
//!   at every start ([`crate::encrypt`]), and a `recovery_key` event comes
//!   before `installed`; `hello` says `encryption` when this PC can have
//!   that, and derisk offers it only then;
//! - `reboot` and `power_off` ask systemd;
//! - after a failed install, `report` writes up the failure
//!   ([`crate::report`]) and answers it as a `report` event for derisk to
//!   show; `report_send` signs in to GitHub and files it, saying
//!   `report_sign_in` with the code to enter, then `reported` or
//!   `report_failed`; `report_cancel` stops waiting for the code. `hello`
//!   names the repository as `report` only when the ISO was given a GitHub
//!   App to sign in with, and derisk offers none of it otherwise.
//!
//! Nothing here decides what lands on the disk, any more than the text
//! interface this replaced did: repart and sysupdate do, from definitions the
//! OS generated.
use std::io::{self, BufRead, Write};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use serde_json::Value;

use crate::disks::Disk;
use crate::report::{Failure, Report};

mod config;
mod installing;
mod messages;
mod reporting;

pub use crate::events::{disks_event, percent, report_event};
pub use crate::request::{Request, parse_request};
pub use config::{Config, encryption, github, release, report_target};
pub use messages::{hello, step_event, steps_event};

use installing::current_disks;
use messages::{failed, report_failed};

/// Serves requests from `input` until it closes, writing events to `output`.
pub fn run(config: &Config, input: impl BufRead, output: impl Write + Send + 'static) {
    let (events, outbox) = mpsc::channel::<Value>();
    // One writer, so an install's events and the answers to other requests
    // never interleave inside a line.
    let writer = thread::spawn(move || {
        let mut output = output;
        for event in outbox {
            if writeln!(output, "{event}")
                .and_then(|()| output.flush())
                .is_err()
            {
                return;
            }
        }
    });
    let mut session = Session::new(config, events);
    for line in input.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        match parse_request(&line) {
            Ok(request) => session.answer(request),
            Err(e) => {
                let _ = session.events.send(failed(e));
            }
        }
    }
    session.finish();
    let _ = writer.join();
}

/// What the requests so far have started and left behind.
struct Session<'a> {
    config: &'a Config,
    events: mpsc::Sender<Value>,
    /// The `hello` last said.
    said: Value,
    /// The disks as the page last saw them.
    listed: Vec<Disk>,
    installing: Option<thread::JoinHandle<()>>,
    /// What the last install that failed left, for a report.
    failure: Arc<Mutex<Option<Failure>>>,
    written: Option<Report>,
    sending: Option<(thread::JoinHandle<()>, Arc<AtomicBool>)>,
}

impl<'a> Session<'a> {
    /// Says `hello`, before anything is asked.
    fn new(config: &'a Config, events: mpsc::Sender<Value>) -> Self {
        let said = hello(config);
        let _ = events.send(said.clone());
        Session {
            config,
            events,
            said,
            listed: Vec::new(),
            installing: None,
            failure: Arc::default(),
            written: None,
            sending: None,
        }
    }

    fn answer(&mut self, request: Request) {
        let busy = self.installing.as_ref().is_some_and(|t| !t.is_finished());
        match request {
            Request::Disks => self.offer_disks(),
            Request::Install(..) if busy => {
                let _ = self.events.send(failed("An install is already running."));
            }
            Request::Install(disks, pin) => self.install(&disks, pin),
            Request::Reboot | Request::PowerOff if busy => {
                let _ = self.events.send(failed("An install is still running."));
            }
            Request::Reboot => power("reboot", &self.events),
            Request::PowerOff => power("poweroff", &self.events),
            Request::Report => self.write_report(),
            Request::ReportSend(_)
                if self.sending.as_ref().is_some_and(|(t, _)| !t.is_finished()) =>
            {
                let _ = self
                    .events
                    .send(report_failed("The report is already being sent."));
            }
            Request::ReportSend(note) => self.send_report(note),
            Request::ReportCancel => self.cancel_report(),
        }
    }

    fn offer_disks(&mut self) {
        // udev mounts a release disk whenever it is plugged in, so
        // derisk hears of one the next time it asks for the disks.
        let now = hello(self.config);
        if now != self.said {
            let _ = self.events.send(now.clone());
            self.said = now;
        }
        self.listed = current_disks(self.config).collect();
        let _ = self.events.send(disks_event(&self.listed));
    }

    /// Stops a report being sent and waits for an install to end.
    fn finish(self) {
        if let Some((t, cancel)) = self.sending {
            cancel.store(true, Ordering::Release);
            let _ = t.join();
        }
        if let Some(t) = self.installing {
            let _ = t.join();
        }
    }
}

fn power(verb: &str, events: &mpsc::Sender<Value>) {
    if let Err(e) = Command::new("systemctl").arg(verb).status() {
        let _ = events.send(failed(format!("systemctl {verb}: {e}")));
    }
}

/// Serves on this process's stdin and stdout.
pub fn serve_stdio(config: &Config) {
    run(config, io::stdin().lock(), io::stdout());
}
