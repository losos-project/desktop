//! The API calls: who may make one, and which file under call/ answers it,
//! by the call's namespace as in api.js.

mod interface;
mod messaging;
mod pages;
mod scripting;
mod storage;
mod tabs;
mod windows;

use serde_json::Value;

use super::{Context, Engine, Kind, Reply, Runtime};
use crate::runtime::context::Origin;

/// The reply is handed back when the call has no answer of its own
/// (`Ok(Some)`), kept by what will answer later (`Ok(None)`), or returned
/// with the error to reject it with.
type Answer = Result<Option<Reply>, (Reply, String)>;

fn value(reply: Reply, v: Value) -> Answer {
    reply.value(&v.to_string());
    Ok(None)
}

fn fail(reply: Reply, msg: impl Into<String>) -> Answer {
    Err((reply, msg.into()))
}

fn unavailable(reply: Reply, method: &str) -> Answer {
    fail(reply, format!("{method} is not available in Danube"))
}

/// Whether a content script may call `method`. It is a web page's guest:
/// messaging and storage, not the browser's tabs, windows or downloads.
fn content_may(method: &str) -> bool {
    matches!(
        method,
        "wait"
            | "ack"
            | "bye"
            | "respond"
            | "runtime.sendMessage"
            | "runtime.connect"
            | "port.post"
            | "port.disconnect"
    ) || method.starts_with("storage.")
}

impl Runtime {
    /// Handles one script message: `hello`, or a call from a registered
    /// context.
    pub(super) fn handle(&mut self, e: &mut Engine, origin: Origin, text: String, reply: Reply) {
        let Ok(request) = serde_json::from_str::<Value>(&text) else {
            reply.error("not JSON");
            return;
        };
        let method = request["m"].as_str().unwrap_or_default().to_owned();
        let args = request["a"].clone();
        if method == "hello" {
            match self.hello(origin, &args) {
                Ok(value) => reply.value(&value.to_string()),
                Err(error) => reply.error(&error),
            }
            return;
        }
        let Some(context) = request["c"]
            .as_str()
            .and_then(|c| self.contexts.get(c))
            .cloned()
        else {
            reply.error("unknown context");
            return;
        };
        // The token counts only from the view that registered it.
        let world_matches = match &origin {
            Origin::Content(_, named) => {
                self.loaded(&context.ext).is_some_and(|l| l.world == *named)
            }
            _ => true,
        };
        if !origin.owns(&context) || !world_matches {
            reply.error("unknown context");
            return;
        }
        if context.kind == Kind::Content && !content_may(&method) {
            reply.error(&format!("{method} is not available to content scripts"));
            return;
        }
        match self.call(e, &context, &method, &args, reply) {
            Ok(Some(reply)) => reply.value("null"),
            Ok(None) => {}
            Err((reply, error)) => reply.error(&error),
        }
    }

    /// One API call, answered by the file its namespace is in.
    fn call(
        &mut self,
        e: &mut Engine,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        if let Some(permission) = self
            .access(&ctx.ext)
            .and_then(|access| access.missing(method))
        {
            return fail(
                reply,
                format!("{method} needs the '{permission}' permission"),
            );
        }
        let namespace = method
            .split_once('.')
            .map_or(method, |(namespace, _)| namespace);
        match namespace {
            "tabs" | "windows" if method != "tabs.sendMessage" => {
                self.tabs_call(e, ctx, method, args, reply)
            }
            "storage" => self.storage_call(ctx, method, args, reply),
            "scripting" => self.scripting_call(e, ctx, method, args, reply),
            "alarms" | "notifications" | "commands" | "action" => {
                self.interface_call(e, ctx, method, args, reply)
            }
            "downloads" | "offscreen" | "permissions" | "webNavigation" => {
                self.pages_call(e, ctx, method, args, reply)
            }
            _ => self.messaging_call(e, ctx, method, args, reply),
        }
    }
}
