//! The thread that owns aria2: passes it what WebKit's thread asks for
//! and sends back how each download is doing.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError};
use serde_json::{json, Value};
use tracing::{debug, info, warn};

use super::aria2::Aria2;
use super::options::add_options;
use super::status::{Status, STATUS_KEYS};
use super::{DownloadId, Request, Update};
use crate::shared::{Command as EngineCommand, Commands, DownloadCommand};

/// How often aria2 is asked how its downloads are doing.
const POLL: Duration = Duration::from_millis(500);

/// Runs until WebKit's thread drops its end of `requests`, which it does
/// when it stops; what is still downloading then is removed with aria2.
pub fn run(requests: Receiver<Request>, commands: &Commands, split: (usize, usize)) {
    let tell = |update: Update| commands.send(EngineCommand::Download(DownloadCommand::Update(update)));
    let mut aria2: Option<Aria2> = None;
    // Each running download's gid and file.
    let mut active: HashMap<DownloadId, (String, PathBuf)> = HashMap::new();
    // Cancelled while aria2 still had it: removed once aria2 says so.
    let mut cancelling: HashSet<DownloadId> = HashSet::new();
    // Cancelled before its Start arrived (WebKit's thread was still
    // fetching its cookies).
    let mut cancelled_early: HashSet<DownloadId> = HashSet::new();
    let mut polled = Instant::now();
    loop {
        let request = if active.is_empty() {
            requests.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            requests.recv_timeout(POLL.saturating_sub(polled.elapsed()))
        };
        match request {
            Ok(Request::Start(job)) => {
                if cancelled_early.remove(&job.id) {
                    remove_partial(&job.path);
                    tell(Update::Cancelled(job.id));
                    continue;
                }
                if aria2.is_none() {
                    match Aria2::start(split) {
                        Ok(started) => aria2 = Some(started),
                        Err(error) => {
                            warn!(%error, "cannot start aria2; WebKit downloads instead");
                            remove_partial(&job.path);
                            tell(Update::Failed {
                                id: job.id,
                                retry: true,
                                started: false,
                                message: error,
                            });
                            continue;
                        }
                    }
                }
                let rpc = aria2.as_ref().expect("started above");
                match rpc.call("aria2.addUri", vec![json!([job.uri]), add_options(&job)]) {
                    Ok(Value::String(gid)) => {
                        info!(id = job.id, gid, "aria2 is downloading");
                        active.insert(job.id, (gid, job.path));
                    }
                    other => {
                        let message = other.err().unwrap_or_else(|| "aria2 gave no gid".into());
                        warn!(id = job.id, message, "aria2 refused a download");
                        remove_partial(&job.path);
                        tell(Update::Failed {
                            id: job.id,
                            retry: true,
                            started: true,
                            message,
                        });
                    }
                }
            }
            Ok(Request::Cancel(id)) => match (active.get(&id), &aria2) {
                (Some((gid, _)), Some(rpc)) => {
                    // forceRemove does not wait for servers to answer a
                    // polite close; the files go once aria2 lets go of them.
                    if let Err(error) = rpc.call("aria2.forceRemove", vec![json!(gid)]) {
                        debug!(id, error, "aria2 had already finished it");
                    }
                    cancelling.insert(id);
                }
                _ => {
                    cancelled_early.insert(id);
                }
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if active.is_empty() || polled.elapsed() < POLL {
            continue;
        }
        polled = Instant::now();
        let Some(rpc) = &aria2 else { continue };
        let ids: Vec<DownloadId> = active.keys().copied().collect();
        let calls = ids
            .iter()
            .map(|id| {
                json!({
                    "methodName": "aria2.tellStatus",
                    "params": [rpc.token(), active[id].0, STATUS_KEYS],
                })
            })
            .collect::<Vec<_>>();
        let answers = match rpc.call_bare("system.multicall", json!([calls])) {
            Ok(Value::Array(answers)) => answers,
            Ok(_) | Err(_) => {
                // aria2 died under us: what it had is fetched again by
                // WebKit, from the start, since its partial file is gone.
                warn!("aria2 stopped answering");
                for (id, (_, path)) in active.drain() {
                    remove_partial(&path);
                    tell(if cancelling.remove(&id) {
                        Update::Cancelled(id)
                    } else {
                        Update::Failed {
                            id,
                            retry: true,
                            started: true,
                            message: "aria2 stopped".into(),
                        }
                    });
                }
                aria2 = None;
                continue;
            }
        };
        for (id, answer) in ids.into_iter().zip(answers) {
            // multicall wraps each result in a one-element array.
            let status = match answer {
                Value::Array(mut one) if !one.is_empty() => Status::read(id, &one.remove(0)),
                other => Status::read(id, &other),
            };
            let Some(status) = status else { continue };
            let finished = !matches!(status, Update::Progress { .. });
            if finished {
                let (gid, path) = active.remove(&id).expect("polled ids are active");
                let _ = rpc.call("aria2.removeDownloadResult", vec![json!(gid)]);
                let cancelled = cancelling.remove(&id);
                if cancelled || matches!(status, Update::Failed { .. }) {
                    remove_partial(&path);
                }
                tell(if cancelled { Update::Cancelled(id) } else { status });
            } else if !cancelling.contains(&id) {
                tell(status);
            }
        }
    }
    // WebKit stopped: what has not finished cannot be resumed from here
    // (docs/not-done.md), so its partial files go with aria2.
    drop(aria2);
    for (_, path) in active.into_values() {
        remove_partial(&path);
    }
}

/// Removes a download's file and aria2's control file beside it.
fn remove_partial(path: &Path) {
    let _ = std::fs::remove_file(path);
    let mut control = path.as_os_str().to_owned();
    control.push(".aria2");
    let _ = std::fs::remove_file(control);
}
