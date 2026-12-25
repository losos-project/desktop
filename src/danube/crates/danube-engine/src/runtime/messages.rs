//! chrome.runtime.sendMessage and chrome.tabs.sendMessage: a message to
//! several contexts, and the one response that answers it.

use std::collections::HashSet;

use serde_json::{json, Value};
use tracing::debug;

use super::background::Queued;
use super::{Context, Reply, Runtime};

/// A runtime.sendMessage waiting for its response.
pub(super) struct Pending {
    reply: Option<Reply>,
    /// Contexts that have not said yet whether they handled it.
    pub(super) outstanding: HashSet<String>,
    /// Every context it was sent to: only they may respond to it.
    pub(super) targets: HashSet<String>,
    /// One said it will respond.
    pub(super) handled: bool,
}

impl Runtime {
    /// Sends `message` from `sender` to `targets`, answering `reply` with
    /// the first response, or `null` when nobody responds.
    pub(super) fn send_message(
        &mut self,
        ext: &str,
        message: Value,
        sender: Value,
        targets: Vec<Context>,
        reply: Reply,
    ) {
        if targets.is_empty() {
            // The background may still be starting; it gets the message
            // once it listens, as Chrome wakes a service worker for it.
            if self
                .loaded(ext)
                .is_some_and(|l| l.background.is_some() && !l.ready)
            {
                let id = self.next_request;
                self.next_request += 1;
                self.pending.insert(
                    id,
                    Pending {
                        reply: Some(reply),
                        outstanding: HashSet::new(),
                        targets: HashSet::new(),
                        handled: true,
                    },
                );
                if let Some(loaded) = self.loaded_mut(ext) {
                    loaded.queued.push(Queued::Message {
                        id,
                        message,
                        sender,
                    });
                }
                return;
            }
            reply.error("Could not establish connection. Receiving end does not exist.");
            return;
        }
        let id = self.next_request;
        self.next_request += 1;
        self.pending.insert(
            id,
            Pending {
                reply: Some(reply),
                outstanding: targets.iter().map(|c| c.token.clone()).collect(),
                targets: targets.iter().map(|c| c.token.clone()).collect(),
                handled: false,
            },
        );
        self.dispatch_message(id, &message, &sender, targets);
    }

    pub(super) fn dispatch_message(
        &mut self,
        id: u64,
        message: &Value,
        sender: &Value,
        targets: Vec<Context>,
    ) {
        for context in targets {
            let item = json!({"t": "message", "id": id, "msg": message, "sender": sender});
            let token = context.token.clone();
            self.deliver(
                &context.token,
                item,
                Some(Box::new(move |rt, _, result| {
                    let handled = match result {
                        Ok(answer) => answer["handled"].as_bool().unwrap_or(false),
                        Err(error) => {
                            debug!(error, "a message could not be delivered");
                            false
                        }
                    };
                    rt.answered(id, &token, handled);
                })),
            );
        }
    }

    /// A target said whether it will respond to message `id`.
    pub(super) fn answered(&mut self, id: u64, token: &str, handled: bool) {
        let Some(pending) = self.pending.get_mut(&id) else {
            return;
        };
        pending.outstanding.remove(token);
        if handled {
            pending.handled = true;
        }
        if pending.outstanding.is_empty() && !pending.handled {
            self.settle(id, None);
        }
    }

    /// Answers message `id` with `response` (`null` for none).
    pub(super) fn settle(&mut self, id: u64, response: Option<Value>) {
        if let Some(mut pending) = self.pending.remove(&id) {
            if let Some(reply) = pending.reply.take() {
                reply.value(&response.unwrap_or(Value::Null).to_string());
            }
        }
    }
}
