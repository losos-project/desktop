//! An install of LosOS's layout in the page's protocol (`crate::serve`): the
//! same `steps`, `step`, `line`, `installed` and `failed` events, and the
//! same failure kept for a report.
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::thread;

use losos_install_core::{Committer, Lsblk, Machine, Unlock};
use serde_json::{Value, json};

use crate::report::{self, Failure};
use crate::stateless::medium::{Facts, Medium};
use crate::stateless::plan;
use crate::stateless::runner::{Console, Said, Stage};
use crate::stateless::target;

/// One install's request, as the page made it.
#[derive(Debug, Clone)]
pub struct Request {
    /// The disks picked, by their `/dev` node.
    pub disks: Vec<PathBuf>,
    /// The disk list's description of them, for a report.
    pub described: String,
    /// Where the flake is copied to.
    pub work: PathBuf,
}

fn stages_event(stages: &[Stage]) -> Value {
    let labels: Vec<&str> = stages.iter().map(|s| s.title()).collect();
    json!({"event": "steps", "labels": labels})
}

fn stage_event(stages: &[Stage], stage: Stage) -> Value {
    let index = stages.iter().position(|s| *s == stage).unwrap_or(0);
    let (count, label) = (stages.len(), stage.title());
    json!({"event": "step", "index": index, "count": count, "label": label, "fraction": null})
}

/// Runs the install on a thread of its own, sending the page's events to
/// `events` and keeping a failure in `failure`.
pub fn start(
    medium: Medium,
    request: Request,
    events: &mpsc::Sender<Value>,
    failure: &std::sync::Arc<Mutex<Option<Failure>>>,
) -> thread::JoinHandle<()> {
    let (events, failure) = (events.clone(), std::sync::Arc::clone(failure));
    thread::spawn(move || run(&medium, &request, &events, &failure))
}

fn run(
    medium: &Medium,
    request: &Request,
    events: &mpsc::Sender<Value>,
    failure: &Mutex<Option<Failure>>,
) {
    let facts = Facts::read(&medium.arch, Path::new("/sys"), Path::new("/dev"));
    // A TPM2 where there is one, else the key file in the initrd. The page
    // offers no choice yet (docs/installer.md).
    let unlock = Unlock::resolve(None, facts.chip).unwrap_or(Unlock::Keyfile);
    let stages = Stage::all(unlock == Unlock::Tpm);
    let _ = events.send(stages_event(&stages));
    let _ = events.send(stage_event(&stages, Stage::Prepare));
    let by_id = Path::new("/dev/disk/by-id");
    let drives: Vec<PathBuf> = request
        .disks
        .iter()
        .map(|d| target::stable_path(d, by_id))
        .collect();
    let (tx, rx) = mpsc::channel();
    let console = Console {
        events: tx,
        path: medium.path.clone(),
    };
    let mut machine = Machine {
        runner: console,
        entropy: PathBuf::from("/dev/urandom"),
        committer: Committer {
            name: "LosOS Desktop installer".into(),
            email: "installer@local".into(),
            message: "The configuration this machine was installed with".into(),
        },
    };
    let options = plan::options(medium, &drives, unlock, facts, &request.work);
    let worker = thread::spawn(move || {
        let plan = options?
            .plan(&Lsblk {
                blockdevices: Vec::new(),
            })
            .map_err(|e| e.to_string())?;
        plan.execute(&mut machine).map_err(|e| e.to_string())
    });
    let mut stage = Stage::Prepare;
    let mut log = VecDeque::with_capacity(report::LOG_LINES);
    for said in rx {
        let _ = events.send(match said {
            Said::Stage(s) if s == stage => continue,
            Said::Stage(s) => {
                stage = s;
                stage_event(&stages, s)
            }
            Said::Line(text) => {
                if log.len() == report::LOG_LINES {
                    log.pop_front();
                }
                log.push_back(text.clone());
                json!({"event": "line", "text": text})
            }
        });
    }
    let result = worker
        .join()
        .unwrap_or_else(|_| Err("the install stopped unexpectedly".into()));
    let _ = events.send(match result {
        Ok(()) => json!({"event": "installed"}),
        Err(message) => {
            let index = stages.iter().position(|s| *s == stage).unwrap_or(0);
            *failure.lock().expect("never poisoned") = Some(Failure {
                step: stage.title().to_owned(),
                position: (index + 1, stages.len()),
                message: message.clone(),
                log,
                disk: request.described.clone(),
            });
            json!({"event": "failed", "message": message})
        }
    });
}

/// [`start`], unless the page asked for a PIN at startup, which this layout
/// does not offer yet: then the page is told so and nothing runs.
pub fn begin(
    medium: Result<Medium, String>,
    request: Request,
    pinned: bool,
    events: &mpsc::Sender<Value>,
    failure: &std::sync::Arc<Mutex<Option<Failure>>>,
) -> Option<thread::JoinHandle<()>> {
    let refused = match (medium, pinned) {
        (Ok(medium), false) => return Some(start(medium, request, events, failure)),
        (Ok(_), true) => "A PIN at startup is not offered with this layout yet.".to_owned(),
        (Err(e), _) => e,
    };
    let _ = events.send(json!({"event": "failed", "message": refused}));
    None
}
