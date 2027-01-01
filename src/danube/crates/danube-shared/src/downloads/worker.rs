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
use super::{DownloadId, Job, Request, Update};
use crate::{Command as EngineCommand, Commands, DownloadCommand};

mod poll;

/// How often aria2 is asked how its downloads are doing.
const POLL: Duration = Duration::from_millis(500);

/// Runs until WebKit's thread drops its end of `requests`, which it does
/// when it stops; what is still downloading then is removed with aria2.
pub fn run(requests: Receiver<Request>, commands: &Commands, split: (usize, usize)) {
    Worker::new(requests, commands, split).run();
}

/// A download aria2 is running.
struct Active {
    /// aria2's own name for it.
    gid: String,
    path: PathBuf,
}

struct Worker<'a> {
    requests: Receiver<Request>,
    commands: &'a Commands,
    split: (usize, usize),
    /// Started with the first download, and again after it died.
    aria2: Option<Aria2>,
    active: HashMap<DownloadId, Active>,
    /// Cancelled while aria2 still had it: removed once aria2 says so.
    cancelling: HashSet<DownloadId>,
    /// Cancelled before its Start arrived (WebKit's thread was still
    /// fetching its cookies).
    cancelled_early: HashSet<DownloadId>,
    /// When aria2 was last asked how its downloads are doing.
    polled: Instant,
}

impl<'a> Worker<'a> {
    fn new(requests: Receiver<Request>, commands: &'a Commands, split: (usize, usize)) -> Self {
        Self {
            requests,
            commands,
            split,
            aria2: None,
            active: HashMap::new(),
            cancelling: HashSet::new(),
            cancelled_early: HashSet::new(),
            polled: Instant::now(),
        }
    }

    fn run(mut self) {
        loop {
            match self.next_request() {
                Ok(Request::Start(job)) => self.start(job),
                Ok(Request::Cancel(id)) => self.cancel(id),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if !self.active.is_empty() && self.polled.elapsed() >= POLL {
                self.poll();
            }
        }
        // WebKit stopped: what has not finished cannot be resumed from here
        // (docs/not-done.md), so its partial files go with aria2.
        drop(self.aria2);
        for Active { path, .. } in self.active.into_values() {
            remove_partial(&path);
        }
    }

    /// Waits for a request, though only until the next poll is due while
    /// anything is downloading.
    fn next_request(&self) -> Result<Request, RecvTimeoutError> {
        if self.active.is_empty() {
            self.requests
                .recv()
                .map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            self.requests
                .recv_timeout(POLL.saturating_sub(self.polled.elapsed()))
        }
    }

    fn tell(&self, update: Update) {
        self.commands
            .send(EngineCommand::Download(DownloadCommand::Update(update)));
    }

    /// Hands `job` to aria2, which is started first if it is not running.
    fn start(&mut self, job: Job) {
        if self.cancelled_early.remove(&job.id) {
            remove_partial(&job.path);
            self.tell(Update::Cancelled(job.id));
            return;
        }
        let running = self
            .aria2
            .take()
            .map_or_else(|| Aria2::start(self.split), Ok);
        let aria2 = match running {
            Ok(aria2) => self.aria2.insert(aria2),
            Err(error) => {
                warn!(%error, "cannot start aria2; WebKit downloads instead");
                self.refused(&job, false, error);
                return;
            }
        };
        match aria2.call("aria2.addUri", vec![json!([job.uri]), add_options(&job)]) {
            Ok(Value::String(gid)) => {
                info!(id = job.id, gid, "aria2 is downloading");
                self.active.insert(
                    job.id,
                    Active {
                        gid,
                        path: job.path,
                    },
                );
            }
            other => {
                let message = other.err().unwrap_or_else(|| "aria2 gave no gid".into());
                warn!(id = job.id, message, "aria2 refused a download");
                self.refused(&job, true, message);
            }
        }
    }

    /// `job` never began: WebKit fetches it instead. `started` says whether
    /// aria2 was running.
    fn refused(&self, job: &Job, started: bool, message: String) {
        remove_partial(&job.path);
        self.tell(Update::Failed {
            id: job.id,
            retry: true,
            started,
            message,
        });
    }

    fn cancel(&mut self, id: DownloadId) {
        let (Some(download), Some(aria2)) = (self.active.get(&id), &self.aria2) else {
            self.cancelled_early.insert(id);
            return;
        };
        // forceRemove does not wait for servers to answer a polite close;
        // the files go once aria2 lets go of them.
        if let Err(error) = aria2.call("aria2.forceRemove", vec![json!(download.gid)]) {
            debug!(id, error, "aria2 had already finished it");
        }
        self.cancelling.insert(id);
    }
}

/// Removes a download's file and aria2's control file beside it.
fn remove_partial(path: &Path) {
    let _ = std::fs::remove_file(path);
    let mut control = path.as_os_str().to_owned();
    control.push(".aria2");
    let _ = std::fs::remove_file(control);
}

#[cfg(test)]
mod tests;
