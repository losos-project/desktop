//! Starting an install, and turning what it does into events.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use serde_json::{Value, json};

use super::messages::failed;
use super::{Config, Session, encryption, github, percent, release, step_event, steps_event};
use crate::catalogue::Catalogue;
use crate::choice::Choice;
use crate::disks::{self, Disk};
use crate::encrypt;
use crate::install::{self, Pin, Plan, Step};
use crate::report::{self, Failure};
use crate::spread::Spread;
use crate::stateless::{
    self,
    medium::{MANIFEST, Medium},
};

/// The disks that can be installed onto, the medium's own left out, and the
/// release disk's: it is being read from, so it is no more a place to install
/// onto than the medium is.
///
/// sysfs and mountinfo are read before this returns; only the release disk's
/// filtering is left to the caller's walk.
pub(super) fn current_disks(config: &Config) -> impl Iterator<Item = Disk> + use<> {
    let sys = Path::new("/sys");
    let info = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let medium = disks::backing_disk(&info, sys, &config.medium);
    let release =
        release(config).and_then(|dir| disks::backing_disk(&info, sys, &dir.to_string_lossy()));
    disks::list(sys, medium.as_deref())
        .into_iter()
        .filter(move |disk| Some(&disk.name) != release.as_ref())
}

impl Session<'_> {
    /// Starts installing onto `disks`, or says why it cannot.
    pub(super) fn install(&mut self, disks: &[PathBuf], pin: Option<Pin>) {
        let config = self.config;
        let choice = match Choice::of(disks, &self.listed, current_disks(config).collect(), config)
        {
            Ok(choice) => choice,
            Err(e) => {
                let _ = self.events.send(failed(e));
                return;
            }
        };
        let described = choice.describe();
        // LosOS's layout, when the medium carries it (stateless/).
        if let Some(medium) = Medium::read(Path::new(MANIFEST)) {
            let pinned = pin.is_some();
            let request = stateless::serve::Request {
                disks: choice.nodes(),
                described,
                work: config.work.join("flake"),
            };
            self.installing =
                stateless::serve::begin(medium, request, pinned, &self.events, &self.failure);
            return;
        }
        let encrypt = match (pin, encryption(config)) {
            (None, _) => None,
            (Some(_), None) => {
                let _ = self.events.send(failed(
                    "This PC cannot ask for a PIN at startup: it needs a TPM 2.0 and UEFI.",
                ));
                return;
            }
            (Some(pin), Some(layout)) => {
                if let Err(e) = encrypt::check_pin(&pin.0) {
                    let _ = self.events.send(failed(e));
                    return;
                }
                Some((choice.layout(layout), pin))
            }
        };
        *self.failure.lock().expect("never poisoned") = None;
        let plan = Plan {
            spread: Spread::over(config, &choice),
            disks: choice,
            repart_definitions: config.repart_definitions.clone(),
            sysupdate_templates: config.sysupdate_templates.clone(),
            esp: config.esp.clone(),
            work: config.work.clone(),
            source: config.source.clone(),
            index: config.index.clone(),
            local: release(config).map(Path::to_path_buf),
            release: github(config),
            bios_boot: config.bios_boot.clone(),
            encrypt,
            catalogue: Catalogue::of(config),
        };
        let events = self.events.clone();
        let failure = Arc::clone(&self.failure);
        self.installing = Some(thread::spawn(move || {
            install_reporting(&plan, &described, &events, &failure);
        }));
    }
}

/// Runs the install and turns its events into the protocol's, keeping what
/// a report of a failure would need in `failure`.
fn install_reporting(
    plan: &Plan,
    disk: &str,
    events: &mpsc::Sender<Value>,
    failure: &Mutex<Option<Failure>>,
) {
    let steps = plan.steps();
    let _ = events.send(steps_event(&steps));
    let (tx, rx) = mpsc::channel();
    let plan = plan.clone();
    let worker = thread::spawn(move || install::run(&plan, &tx));
    let mut step = Step::Partition;
    let mut log = std::collections::VecDeque::with_capacity(report::LOG_LINES);
    for event in rx {
        let out = match event {
            install::Event::Step(s) => {
                step = s;
                step_event(&steps, s, None)
            }
            install::Event::Line(text) => {
                if step == Step::Download
                    && let Some(fraction) = percent(&text)
                {
                    let _ = events.send(step_event(&steps, step, Some(fraction)));
                }
                // A download's progress lines would push out everything
                // that says why it stopped.
                if percent(&text).is_none() {
                    if log.len() == report::LOG_LINES {
                        log.pop_front();
                    }
                    log.push_back(text.clone());
                }
                json!({"event": "line", "text": text})
            }
            // Never in the log a report carries.
            install::Event::RecoveryKey(key) => json!({"event": "recovery_key", "key": key}),
            install::Event::Finished(Ok(())) => json!({"event": "installed"}),
            install::Event::Finished(Err(e)) => {
                let index = steps.iter().position(|s| *s == step).unwrap_or(0);
                *failure.lock().expect("never poisoned") = Some(Failure {
                    step: step.title().to_owned(),
                    position: (index + 1, steps.len()),
                    message: e.clone(),
                    log: std::mem::take(&mut log),
                    disk: disk.to_owned(),
                });
                failed(e)
            }
        };
        let _ = events.send(out);
    }
    let _ = worker.join();
}
