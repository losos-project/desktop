//! Which contexts a message reaches, and what they are told of its sender.

use serde_json::{json, Value};

use crate::runtime::{Context, Engine, Kind, Runtime, TabId};

impl Runtime {
    /// The contexts of extension `ext` that `runtime.sendMessage` reaches:
    /// its pages, not its content scripts, and not the sender.
    pub(in crate::runtime) fn extension_contexts(&self, ext: &str, except: &str) -> Vec<Context> {
        self.contexts
            .values()
            .filter(|c| c.ext == ext && c.kind != Kind::Content && c.token != except)
            .cloned()
            .collect()
    }

    /// The contexts in `tab` that `tabs.sendMessage` reaches: content
    /// scripts and extension frames, in one frame or all.
    pub(in crate::runtime) fn tab_contexts(
        &self,
        ext: &str,
        tab: TabId,
        frame_id: Option<u32>,
    ) -> Vec<Context> {
        self.contexts
            .values()
            .filter(|c| {
                c.ext == ext && c.tab == Some(tab) && frame_id.is_none_or(|f| c.frame_id == f)
            })
            .cloned()
            .collect()
    }

    pub(in crate::runtime) fn sender_json(&self, context: &Context, e: &Engine) -> Value {
        let mut sender =
            json!({"id": context.ext, "url": context.url, "origin": origin_of(&context.url)});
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

pub(in crate::runtime) fn origin_of(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => format!("{scheme}://{}", rest.split('/').next().unwrap_or("")),
        None => "null".to_owned(),
    }
}
