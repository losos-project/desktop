//! Asking aria2 how its downloads are doing, and what each answer leads to.

use std::time::Instant;

use serde_json::{json, Value};
use tracing::warn;

use super::super::status::{Status, STATUS_KEYS};
use super::{remove_partial, Active, DownloadId, Update, Worker};

impl Worker<'_> {
    /// Asks aria2 how every running download is doing, in one call.
    pub(super) fn poll(&mut self) {
        self.polled = Instant::now();
        let Some(aria2) = &self.aria2 else { return };
        let token = aria2.token();
        let (ids, calls): (Vec<DownloadId>, Vec<Value>) = self
            .active
            .iter()
            .map(|(id, download)| {
                let params = json!([token, download.gid, STATUS_KEYS]);
                (
                    *id,
                    json!({"methodName": "aria2.tellStatus", "params": params}),
                )
            })
            .unzip();
        let Ok(Value::Array(answers)) = aria2.call_bare("system.multicall", &json!([calls])) else {
            self.aria2_died();
            return;
        };
        for (id, answer) in ids.into_iter().zip(answers) {
            // multicall wraps each result in a one-element array.
            let status = match answer {
                Value::Array(mut one) if !one.is_empty() => Status::read(id, &one.remove(0)),
                other => Status::read(id, &other),
            };
            match status {
                Some(progress @ Update::Progress { .. }) => {
                    if !self.cancelling.contains(&id) {
                        self.tell(progress);
                    }
                }
                Some(ending) => self.finished(id, ending),
                None => {}
            }
        }
    }

    /// aria2 died under us: what it had is fetched again by WebKit, from the
    /// start, since its partial file is gone.
    fn aria2_died(&mut self) {
        warn!("aria2 stopped answering");
        for (id, Active { path, .. }) in std::mem::take(&mut self.active) {
            remove_partial(&path);
            let update = if self.cancelling.remove(&id) {
                Update::Cancelled(id)
            } else {
                Update::Failed {
                    id,
                    retry: true,
                    started: true,
                    message: "aria2 stopped".into(),
                }
            };
            self.tell(update);
        }
        self.aria2 = None;
    }

    /// aria2 is done with a download, which `ending` says how.
    fn finished(&mut self, id: DownloadId, ending: Update) {
        let Some(Active { gid, path }) = self.active.remove(&id) else {
            return;
        };
        if let Some(aria2) = &self.aria2 {
            let _ = aria2.call("aria2.removeDownloadResult", vec![json!(gid)]);
        }
        let cancelled = self.cancelling.remove(&id);
        if cancelled || matches!(ending, Update::Failed { .. }) {
            remove_partial(&path);
        }
        self.tell(if cancelled {
            Update::Cancelled(id)
        } else {
            ending
        });
    }
}
