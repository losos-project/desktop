//! Handing contexts what they have to be told: each item waits in the
//! context's queue until its `wait` comes for it.

use serde_json::{json, Value};

use super::{Engine, Kind, Runtime};

/// What runs once a context has taken a delivery: its answer, or the
/// error saying it went away first.
pub(super) type Done = Box<dyn FnOnce(&mut Runtime, &mut Engine, Result<Value, String>)>;

impl Runtime {
    /// Queues `item` for the context `token`, handing it over at once if
    /// the context is waiting; `done` gets the context's answer.
    pub(super) fn deliver(&mut self, token: &str, mut item: Value, done: Option<Done>) {
        let seq = self.next_seq;
        self.next_seq += 1;
        item["seq"] = json!(seq);
        if let Some(done) = done {
            item["ack"] = json!(true);
            self.acks.insert(seq, (token.to_owned(), done));
        }
        self.queues.entry(token.to_owned()).or_default().push(item);
        self.flush(token);
    }

    /// Answers the context's `wait` with everything queued for it.
    pub(super) fn flush(&mut self, token: &str) {
        if self.queues.get(token).is_none_or(Vec::is_empty) {
            return;
        }
        let Some(reply) = self.waiters.remove(token) else {
            return;
        };
        let items = self.queues.remove(token).unwrap_or_default();
        reply.value(&Value::Array(items).to_string());
    }

    /// Fires `chrome.<ns>.<event>` in every page context of `ext` (and in
    /// its content scripts too for `all`).
    pub(super) fn fire(&mut self, ext: &str, ns: &str, event: &str, args: Value, all: bool) {
        let mut item = json!({"t": "event", "ns": ns, "ev": event});
        item["args"] = args;
        let tokens: Vec<String> = self
            .contexts
            .values()
            .filter(|c| c.ext == ext && (all || c.kind != Kind::Content))
            .map(|c| c.token.clone())
            .collect();
        for token in tokens {
            self.deliver(&token, item.clone(), None);
        }
    }

    /// Delivers `item` to every page context of `ext`.
    pub(super) fn tell_pages(&mut self, ext: &str, item: &Value) {
        let tokens: Vec<String> = self
            .contexts
            .values()
            .filter(|c| c.ext == ext && c.kind != Kind::Content)
            .map(|c| c.token.clone())
            .collect();
        for token in tokens {
            self.deliver(&token, item.clone(), None);
        }
    }
}
