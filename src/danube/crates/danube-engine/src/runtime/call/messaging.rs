//! A context's own calls (`wait`, `ack`, `bye`, `ready`, `respond`), messages,
//! ports and the rest of chrome.runtime.

use serde_json::{json, Value};

use super::{done, fail, unavailable, value, Answer};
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
                Answer::Later
            }
            "ack" => {
                // Only the context it was delivered to can answer for it.
                let seq = a(0).as_u64().filter(|seq| {
                    self.acks
                        .get(seq)
                        .is_some_and(|(token, _)| *token == ctx.token)
                });
                if let Some((_, taken)) = seq.and_then(|seq| self.acks.remove(&seq)) {
                    taken(self, e, Ok(a(1).clone()));
                }
                done(reply)
            }
            "bye" => {
                self.drop_context(&ctx.token);
                done(reply)
            }
            "ready" => {
                self.background_ready(&ext);
                self.first_run(&ext);
                done(reply)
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
                done(reply)
            }
            "runtime.sendMessage" => {
                let sender = self.sender_json(ctx, e);
                let targets = self.extension_contexts(&ext, &ctx.token);
                self.send_message(&ext, a(0).clone(), sender, targets, reply);
                Answer::Later
            }
            "tabs.sendMessage" => {
                let Some(tab) = a(0).as_u64() else {
                    return fail(reply, "tabs.sendMessage needs a tab id");
                };
                let frame = frame_id(&a(2)["frameId"]);
                let sender = self.sender_json(ctx, e);
                let targets = self.tab_contexts(&ext, tab, frame);
                if targets.is_empty() {
                    return fail(
                        reply,
                        "Could not establish connection. Receiving end does not exist.",
                    );
                }
                self.send_message(&ext, a(1).clone(), sender, targets, reply);
                Answer::Later
            }
            "runtime.connect" => {
                let name = a(0).as_str().unwrap_or_default().to_owned();
                let tab = a(1).as_u64();
                let frame = frame_id(a(2));
                let port = self.connect(e, ctx, name, tab, frame);
                value(reply, json!({"port": port}))
            }
            "port.post" => {
                if let Some(port) = a(0).as_u64() {
                    self.port_post(port, &ctx.token, a(1));
                }
                done(reply)
            }
            "port.disconnect" => {
                if let Some(port) = a(0).as_u64() {
                    self.disconnect(port, &ctx.token);
                }
                done(reply)
            }
            "runtime.getContexts" => {
                let list = self.contexts_json(&ext, a(0));
                value(reply, json!(list))
            }
            "runtime.openOptionsPage" => {
                self.open_options(e, &ext);
                done(reply)
            }
            "runtime.reload" => {
                later(Command::Extensions(ExtCommand::Reload(Some(ext))));
                done(reply)
            }
            _ => unavailable(reply, method),
        }
    }

    /// The pages of extension `ext` as chrome.runtime.ExtensionContext, of
    /// the types `filter` names if it names any.
    fn contexts_json(&self, ext: &str, filter: &Value) -> Vec<Value> {
        let types: Option<Vec<&str>> = filter["contextTypes"]
            .as_array()
            .map(|types| types.iter().filter_map(Value::as_str).collect());
        self.contexts
            .values()
            .filter(|c| c.ext == ext && c.kind != Kind::Content)
            .filter(|c| {
                types
                    .as_ref()
                    .is_none_or(|types| types.contains(&c.kind.context_type()))
            })
            .map(|c| {
                json!({
                    "contextType": c.kind.context_type(),
                    "contextId": c.public,
                    "tabId": c.tab.map_or(json!(-1), |tab| json!(tab)),
                    "windowId": if c.tab.is_some() { 1 } else { -1 },
                    "frameId": c.frame_id,
                    "documentId": c.public,
                    "documentUrl": c.url,
                    "documentOrigin": origin_of(&c.url),
                    "incognito": false,
                })
            })
            .collect()
    }
}

/// The frame a call names, or `None` for every frame. A number no frame
/// can have stays one no frame has.
fn frame_id(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .map(|id| u32::try_from(id).unwrap_or(u32::MAX))
}
