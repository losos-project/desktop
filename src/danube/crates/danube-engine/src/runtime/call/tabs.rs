//! chrome.tabs, and windows.create, which opens one.

use serde_json::{json, Value};

use super::{done, fail, value, Answer};
use crate::runtime::{Access, Context, Engine, Reply, Runtime, TabId};
use crate::Entry;
use danube_extensions::manifest::{pattern_matches, strings};

/// The answer of a call that names a tab there is not.
fn no_tab(reply: Reply, id: TabId) -> Answer {
    fail(reply, format!("No tab with id: {id}."))
}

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
        let ext = ctx.ext.as_str();
        match method {
            "tabs.query" => {
                let list: Vec<Value> = e
                    .tabs
                    .iter()
                    .filter(|tab| self.tab_matches(e, ext, tab, a(0)))
                    .map(|tab| self.tab_json(ext, tab, e.active == Some(tab.id)))
                    .collect();
                value(reply, json!(list))
            }
            "tabs.get" => match a(0).as_u64() {
                Some(id) => self.answer_tab(e, ext, id, reply),
                None => fail(reply, "tabs.get needs a tab id"),
            },
            "tabs.getCurrent" => match ctx.tab.and_then(|id| e.entry(id)) {
                Some(entry) => self.answer_tab(e, ext, entry.id, reply),
                None => value(reply, Value::Null),
            },
            "tabs.create" | "windows.create" => {
                self.create_tab(e, ext, a(0), method == "windows.create", reply)
            }
            "tabs.update" => match a(0).as_u64().or(ctx.tab).or(e.active) {
                Some(id) => self.update_tab(e, ext, id, a(1), reply),
                None => fail(reply, "no active tab"),
            },
            "tabs.remove" => {
                let ids: Vec<TabId> = match a(0) {
                    Value::Number(n) => n.as_u64().into_iter().collect(),
                    Value::Array(a) => a.iter().filter_map(Value::as_u64).collect(),
                    _ => Vec::new(),
                };
                for id in ids {
                    e.close(id);
                }
                done(reply)
            }
            "tabs.reload" | "tabs.goBack" | "tabs.goForward" => {
                let id = a(0).as_u64().or(e.active);
                if let Some(page) = id.and_then(|id| e.page(id)) {
                    match method {
                        "tabs.goBack" => page.go_back(),
                        "tabs.goForward" => page.go_forward(),
                        _ => page.reload(),
                    }
                }
                done(reply)
            }
            _ => self.windows_call(e, ctx, method, args, reply),
        }
    }

    /// Answers with tab `id`, as extension `ext` may see it.
    fn answer_tab(&self, e: &Engine, ext: &str, id: TabId, reply: Reply) -> Answer {
        let Some(entry) = e.entry(id) else {
            return no_tab(reply, id);
        };
        value(reply, self.tab_json(ext, entry, e.active == Some(id)))
    }

    /// Whether `tab` is one that tabs.query's `query` asks for.
    fn tab_matches(&self, e: &Engine, ext: &str, tab: &Entry, query: &Value) -> bool {
        let is_active = e.active == Some(tab.id);
        if query["active"].as_bool().is_some_and(|a| a != is_active) {
            return false;
        }
        let patterns = match &query["url"] {
            Value::String(one) => vec![one.clone()],
            several => strings(several),
        };
        if !patterns.is_empty() {
            // Matching an address tells it, so only an extension that may
            // know it may ask about it.
            let uri = tab.page.uri();
            let may = self
                .access(ext)
                .is_some_and(|access| access.may_know(tab.id, &uri));
            if !may || !patterns.iter().any(|p| pattern_matches(p, &uri)) {
                return false;
            }
        }
        query["status"]
            .as_str()
            .is_none_or(|status| (status == "loading") == tab.page.is_loading())
    }

    /// Opens a tab as `props` say, and answers with it, or with the window
    /// that stands for it.
    fn create_tab(
        &self,
        e: &mut Engine,
        ext: &str,
        props: &Value,
        as_window: bool,
        reply: Reply,
    ) -> Answer {
        let url = props["url"].as_str();
        if url.is_some_and(Access::is_script) {
            return fail(reply, "A tab cannot open a javascript: address.");
        }
        let url = url.map(|u| Self::absolute(ext, u));
        let id = e.open(url.as_deref(), None);
        let active =
            props["active"].as_bool().unwrap_or(true) && props["focused"].as_bool().unwrap_or(true);
        if active {
            e.activate(id);
        }
        let Some(entry) = e.entry(id) else {
            return no_tab(reply, id);
        };
        let tab = self.tab_json(ext, entry, active);
        if as_window {
            let window = Self::window_json(e, Some(1000 + id), Some(vec![tab]));
            return value(reply, window);
        }
        value(reply, tab)
    }

    /// Loads what `props` say in tab `id`, brings it to the front if they
    /// say so, and answers with it.
    fn update_tab(
        &self,
        e: &mut Engine,
        ext: &str,
        id: TabId,
        props: &Value,
        reply: Reply,
    ) -> Answer {
        if let Some(url) = props["url"].as_str() {
            if Access::is_script(url) {
                return fail(reply, "A tab cannot open a javascript: address.");
            }
            let Some(page) = e.page(id) else {
                return no_tab(reply, id);
            };
            page.load_uri(&Self::absolute(ext, url));
        }
        if props["active"].as_bool() == Some(true) {
            e.activate(id);
        }
        self.answer_tab(e, ext, id, reply)
    }
}
