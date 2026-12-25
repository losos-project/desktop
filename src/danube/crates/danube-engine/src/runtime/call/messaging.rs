//! A context's own calls (`wait`, `ack`, `bye`, `ready`, `respond`), messages,
//! ports and the rest of chrome.runtime.

use serde_json::{json, Value};

use super::{fail, unavailable, value, Answer};
use crate::{
    later,
    runtime::contexts::origin_of,
    runtime::{Context, Engine, Kind, Reply, Runtime},
};
use danube_shared::{Command, ExtCommand};

impl Runtime {
    /// Deliveries, messages, ports and chrome.runtime.
    pub(super) fn messaging_call(
        &mut self,
        e: &mut Engine,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let a = |n: usize| &args[n];
        let ext = ctx.ext.clone();
        match method {
            "wait" => {
                // A second wait from the same context replaces the first,
                // which goes back empty.
                if let Some(old) = self.waiters.insert(ctx.token.clone(), reply) {
                    old.value("[]");
                }
                self.flush(&ctx.token);
                Ok(None)
            }
            "ack" => {
                // Only the context it was delivered to can answer for it.
                let seq = a(0).as_u64().filter(|seq| {
                    self.acks
                        .get(seq)
                        .is_some_and(|(token, _)| *token == ctx.token)
                });
                if let Some((_, done)) = seq.and_then(|seq| self.acks.remove(&seq)) {
                    done(self, e, Ok(a(1).clone()));
                }
                Ok(Some(reply))
            }
            "bye" => {
                self.drop_context(&ctx.token);
                Ok(Some(reply))
            }
            "ready" => {
                self.background_ready(&ext);
                self.first_run(&ext);
                Ok(Some(reply))
            }
            "respond" => {
                // Only a context the message was sent to can respond to it.
                let id = a(0).as_u64().filter(|id| {
                    self.pending
                        .get(id)
                        .is_some_and(|p| p.targets.contains(&ctx.token))
                });
                if let Some(id) = id {
                    self.settle(id, Some(a(1).clone()));
                }
                Ok(Some(reply))
            }
            "runtime.sendMessage" => {
                let sender = self.sender_json(ctx, e);
                let targets = self.extension_contexts(&ext, &ctx.token);
                self.send_message(&ext, a(0).clone(), sender, targets, reply);
                Ok(None)
            }
            "tabs.sendMessage" => {
                let Some(tab) = a(0).as_u64() else {
                    return fail(reply, "tabs.sendMessage needs a tab id");
                };
                let frame = a(2)["frameId"].as_u64().map(|f| f as u32);
                let sender = self.sender_json(ctx, e);
                let targets = self.tab_contexts(&ext, tab, frame);
                if targets.is_empty() {
                    return fail(
                        reply,
                        "Could not establish connection. Receiving end does not exist.",
                    );
                }
                self.send_message(&ext, a(1).clone(), sender, targets, reply);
                Ok(None)
            }
            "runtime.connect" => {
                let name = a(0).as_str().unwrap_or_default().to_owned();
                let tab = a(1).as_u64();
                let frame = a(2).as_u64().map(|f| f as u32);
                let port = self.connect(e, ctx, name, tab, frame);
                value(reply, json!({"port": port}))
            }
            "port.post" => {
                if let Some(port) = a(0).as_u64() {
                    self.port_post(port, &ctx.token, a(1).clone());
                }
                Ok(Some(reply))
            }
            "port.disconnect" => {
                if let Some(port) = a(0).as_u64() {
                    self.disconnect(port, &ctx.token);
                }
                Ok(Some(reply))
            }
            "runtime.getContexts" => {
                let filter = a(0);
                let types: Option<Vec<&str>> = filter["contextTypes"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).collect());
                let list: Vec<Value> = self
                    .contexts
                    .values()
                    .filter(|c| c.ext == ext && c.kind != Kind::Content)
                    .filter(|c| {
                        types
                            .as_ref()
                            .is_none_or(|t| t.contains(&c.kind.context_type()))
                    })
                    .map(|c| {
                        json!({
                            "contextType": c.kind.context_type(),
                            "contextId": c.public,
                            "tabId": c.tab.map_or(-1, |t| t as i64),
                            "windowId": if c.tab.is_some() { 1 } else { -1 },
                            "frameId": c.frame_id,
                            "documentId": c.public,
                            "documentUrl": c.url,
                            "documentOrigin": origin_of(&c.url),
                            "incognito": false,
                        })
                    })
                    .collect();
                value(reply, json!(list))
            }
            "runtime.openOptionsPage" => {
                self.open_options(e, &ext);
                Ok(Some(reply))
            }
            "runtime.reload" => {
                later(Command::Extensions(ExtCommand::Reload(Some(ext))));
                Ok(Some(reply))
            }
            _ => unavailable(reply, method),
        }
    }
}
