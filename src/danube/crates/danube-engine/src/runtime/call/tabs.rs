//! chrome.tabs, and windows.create, which opens one.

use serde_json::{json, Value};

use super::{fail, value, Answer};
use crate::runtime::{Access, Context, Engine, Reply, Runtime};
use danube_extensions::manifest::pattern_matches;

impl Runtime {
    /// chrome.tabs, and windows.create, which opens a tab.
    pub(super) fn tabs_call(
        &self,
        e: &mut Engine,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let a = |n: usize| &args[n];
        let ext = ctx.ext.clone();
        macro_rules! tab_entry {
            ($id:expr) => {
                match e.tabs.iter().find(|t| t.id == $id) {
                    Some(entry) => entry,
                    None => return fail(reply, format!("No tab with id: {}.", $id)),
                }
            };
        }
        match method {
            "tabs.query" => {
                let q = a(0);
                let list: Vec<Value> = e
                    .tabs
                    .iter()
                    .filter(|t| {
                        q["active"]
                            .as_bool()
                            .is_none_or(|active| (e.active == Some(t.id)) == active)
                    })
                    .filter(|t| {
                        let patterns: Vec<String> = match &q["url"] {
                            Value::String(s) => vec![s.clone()],
                            Value::Array(a) => a
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect(),
                            _ => Vec::new(),
                        };
                        // Matching an address tells it, so only an extension
                        // that may know it may ask about it.
                        let uri = t.page.uri();
                        let may = self
                            .access(&ext)
                            .is_some_and(|access| access.may_know(t.id, &uri));
                        patterns.is_empty()
                            || (may && patterns.iter().any(|p| pattern_matches(p, &uri)))
                    })
                    .filter(|t| {
                        q["status"]
                            .as_str()
                            .is_none_or(|s| (s == "loading") == t.page.is_loading())
                    })
                    .map(|t| self.tab_json(&ext, t, e.active == Some(t.id)))
                    .collect();
                value(reply, json!(list))
            }
            "tabs.get" => {
                let Some(id) = a(0).as_u64() else {
                    return fail(reply, "tabs.get needs a tab id");
                };
                let entry = tab_entry!(id);
                value(reply, self.tab_json(&ext, entry, e.active == Some(id)))
            }
            "tabs.getCurrent" => match ctx.tab.and_then(|id| e.tabs.iter().find(|t| t.id == id)) {
                Some(entry) => value(
                    reply,
                    self.tab_json(&ext, entry, e.active == Some(entry.id)),
                ),
                None => value(reply, Value::Null),
            },
            "tabs.create" | "windows.create" => {
                let props = a(0);
                if props["url"].as_str().is_some_and(Access::is_script) {
                    return fail(reply, "A tab cannot open a javascript: address.");
                }
                let url = props["url"].as_str().map(|u| self.absolute(&ext, u));
                let id = e.open(url.as_deref(), None);
                let active = props["active"].as_bool().unwrap_or(true)
                    && props["focused"].as_bool().unwrap_or(true);
                if active {
                    e.activate(id);
                }
                let entry = tab_entry!(id);
                let tab = self.tab_json(&ext, entry, active);
                if method == "windows.create" {
                    return value(
                        reply,
                        Self::window_json(e, Some(1000 + id), Some(vec![tab])),
                    );
                }
                value(reply, tab)
            }
            "tabs.update" => {
                let Some(id) = a(0).as_u64().or(ctx.tab).or(e.active) else {
                    return fail(reply, "no active tab");
                };
                let props = a(1);
                if let Some(url) = props["url"].as_str() {
                    if Access::is_script(url) {
                        return fail(reply, "A tab cannot open a javascript: address.");
                    }
                    let url = self.absolute(&ext, url);
                    tab_entry!(id).page.load_uri(&url);
                }
                if props["active"].as_bool() == Some(true) {
                    e.activate(id);
                }
                let entry = tab_entry!(id);
                value(reply, self.tab_json(&ext, entry, e.active == Some(id)))
            }
            "tabs.remove" => {
                let ids: Vec<u64> = match a(0) {
                    Value::Number(n) => n.as_u64().into_iter().collect(),
                    Value::Array(a) => a.iter().filter_map(Value::as_u64).collect(),
                    _ => Vec::new(),
                };
                for id in ids {
                    e.close(id);
                }
                Ok(Some(reply))
            }
            "tabs.reload" => {
                if let Some(entry) = a(0)
                    .as_u64()
                    .or(e.active)
                    .and_then(|id| e.tabs.iter().find(|t| t.id == id))
                {
                    entry.page.reload();
                }
                Ok(Some(reply))
            }
            "tabs.goBack" | "tabs.goForward" => {
                if let Some(entry) = a(0)
                    .as_u64()
                    .or(e.active)
                    .and_then(|id| e.tabs.iter().find(|t| t.id == id))
                {
                    if method == "tabs.goBack" {
                        entry.page.go_back();
                    } else {
                        entry.page.go_forward();
                    }
                }
                Ok(Some(reply))
            }
            _ => self.windows_call(e, ctx, method, args, reply),
        }
    }
}
