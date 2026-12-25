//! The contexts api.js runs in, from their `hello` until they go, and which
//! of them a message reaches. context.rs has what each is.

use std::collections::HashSet;

use serde_json::{json, Value};
use tracing::debug;

use super::{Context, Engine, Kind, Runtime, TabId};
use crate::extensions::context::{Claim, Known, Origin};
use crate::extensions::token::Token;

impl Runtime {
    /// Registers the context `hello` describes; its answer.
    pub(super) fn hello(&mut self, origin: Origin, args: &Value) -> Result<Value, String> {
        let info = &args[0];
        let claim = Claim::read(info)?;
        let loaded = self.loaded(claim.ext).ok_or("no such extension")?;
        let view = match origin {
            Origin::View(serial) => self.view(serial).map(|v| v.ext.as_str()),
            _ => None,
        };
        let secret = self.secrets.of(claim.ext);
        claim.check(&origin, &Known { world: &loaded.world, secret, view })?;
        let (ext, kind) = (claim.ext.to_owned(), claim.kind);
        let url = info["url"].as_str().unwrap_or_default().to_owned();
        let (view, tab, kind) = match origin {
            Origin::View(serial) => {
                let v = self.view(serial).ok_or("the view is gone")?;
                (Some(serial), None, v.kind)
            }
            Origin::Tab(tab) | Origin::Content(tab, _) => (None, Some(tab), kind),
        };
        let frame_id = if info["top"].as_bool().unwrap_or(true) {
            0
        } else {
            self.next_frame_id += 1;
            self.next_frame_id
        };
        let token = Token::random();
        let context = Context {
            token: token.clone(),
            public: Token::random(),
            ext,
            kind,
            view,
            tab,
            frame_id,
            url,
        };
        debug!(id = context.public, ext = context.ext, url = context.url, "an extension context registered");
        self.contexts.insert(token.clone(), context);
        Ok(json!({"ctx": token, "tab": tab, "frameId": frame_id, "kind": kind.name()}))
    }

    pub(super) fn drop_contexts(&mut self, which: impl Fn(&Context) -> bool) {
        let gone: Vec<String> = self.contexts.values().filter(|c| which(c)).map(|c| c.token.clone()).collect();
        for token in gone {
            self.drop_context(&token);
        }
    }

    pub(super) fn drop_context(&mut self, token: &str) {
        let Some(context) = self.contexts.remove(token) else { return };
        debug!(?context, "an extension context went");
        // Its `wait` is not answered: the page it was in is gone or going.
        self.waiters.remove(token);
        self.queues.remove(token);
        // What was owed by it is owed no longer; the callers hear so once
        // the engine can be passed to them.
        let owed: Vec<u64> = self.acks.iter().filter(|(_, (t, _))| t == token).map(|(seq, _)| *seq).collect();
        for seq in owed {
            if let Some((_, done)) = self.acks.remove(&seq) {
                self.dropped.push(done);
            }
        }
        // Messages it was asked about are not coming.
        let ids: Vec<u64> = self.pending.iter().filter(|(_, p)| p.outstanding.contains(token)).map(|(id, _)| *id).collect();
        for id in ids {
            self.answered(id, token, false);
        }
        // Its ports close.
        let ports: Vec<u64> = self
            .ports
            .iter()
            .filter(|(_, p)| p.creator == token || p.offered.iter().any(|a| a == token))
            .map(|(id, _)| *id)
            .collect();
        for port in ports {
            self.disconnect(port, token);
        }
        // A background that reloads is not listening until it says so.
        if context.kind == Kind::Background && context.frame_id == 0 {
            if let Some(loaded) = self.loaded_mut(&context.ext) {
                loaded.ready = false;
            }
        }
    }

    /// Drops the contexts that have had something waiting for them, and
    /// no `wait` of theirs held, since the last sweep: their page went
    /// without saying `bye` (it crashed, or was torn down mid-script), and
    /// a message to them would otherwise never be answered.
    ///
    /// A page busy for longer (deriving a key, say) looks the same, so
    /// api.js registers again if it finds itself dropped. The contexts of
    /// extension views are never swept: their view's load and close
    /// events say when they go, and a background busy that long would
    /// lose what was sent to it.
    pub(super) fn sweep(&mut self) {
        let waiting: HashSet<String> = self
            .queues
            .iter()
            .filter(|(token, queue)| !queue.is_empty() && !self.waiters.contains_key(*token))
            .filter(|(token, _)| self.contexts.get(*token).is_some_and(|c| c.view.is_none()))
            .map(|(token, _)| token.clone())
            .collect();
        let gone: Vec<String> = waiting.intersection(&self.stale).cloned().collect();
        for token in gone {
            debug!(id = self.contexts.get(&token).map(|c| &c.public), "an extension context stopped answering");
            self.drop_context(&token);
        }
        self.stale = waiting;
    }

    /// The contexts of extension `ext` that `runtime.sendMessage` reaches:
    /// its pages, not its content scripts, and not the sender.
    pub(super) fn extension_contexts(&self, ext: &str, except: &str) -> Vec<Context> {
        self.contexts
            .values()
            .filter(|c| c.ext == ext && c.kind != Kind::Content && c.token != except)
            .cloned()
            .collect()
    }

    /// The contexts in `tab` that `tabs.sendMessage` reaches: content
    /// scripts and extension frames, in one frame or all.
    pub(super) fn tab_contexts(&self, ext: &str, tab: TabId, frame_id: Option<u32>) -> Vec<Context> {
        self.contexts
            .values()
            .filter(|c| c.ext == ext && c.tab == Some(tab) && frame_id.is_none_or(|f| c.frame_id == f))
            .cloned()
            .collect()
    }

    pub(super) fn sender_json(&self, context: &Context, e: &Engine) -> Value {
        let mut sender = json!({"id": context.ext, "url": context.url, "origin": origin_of(&context.url)});
        if let Some(tab) = context.tab {
            if let Some(entry) = e.tabs.iter().find(|t| t.id == tab) {
                sender["tab"] = self.tab_json(&context.ext, entry, e.active == Some(tab));
                sender["frameId"] = json!(context.frame_id);
            }
        }
        sender["documentId"] = json!(context.public);
        sender
    }
}

pub(super) fn origin_of(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => format!("{scheme}://{}", rest.split('/').next().unwrap_or("")),
        None => "null".to_owned(),
    }
}
