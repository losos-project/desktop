//! What extensions are told about tabs and windows. A tab's address and title
//! go only to an extension that may know them (danube-extensions), so what one is told
//! is put together for each.

use std::collections::HashSet;

use serde_json::{json, Value};

use super::{now_ms, Engine, Runtime, TabId};
use crate::{Entry, TabChange};
use danube_webkit::ffi::{WEBKIT_LOAD_COMMITTED, WEBKIT_LOAD_FINISHED, WEBKIT_LOAD_STARTED};

impl Runtime {
    /// chrome.tabs.Tab for `entry`, as extension `ext` may see it.
    pub(super) fn tab_json(&self, ext: &str, entry: &Entry, active: bool) -> Value {
        let uri = entry.page.uri();
        let mut tab = json!({
            "id": entry.id,
            "index": entry.id.saturating_sub(1),
            "windowId": 1,
            "active": active,
            "highlighted": active,
            "selected": active,
            "pinned": false,
            "pendingUrl": Value::Null,
            "status": if entry.page.is_loading() { "loading" } else { "complete" },
            "incognito": false,
            "audible": false,
            "discarded": false,
            "autoDiscardable": true,
            "groupId": -1,
            "frozen": false,
        });
        let knows = |url: &str| {
            self.access(ext)
                .is_some_and(|access| access.may_know(entry.id, url))
        };
        // The title is the page's that runs, which is not always the one at
        // the address the tab is going to. An address that is not certain is
        // told to none but those who may know every one.
        if knows(&entry.committed.address(&uri).unwrap_or_default()) {
            tab["title"] = json!(entry.page.title());
        }
        if knows(&uri) {
            tab["url"] = json!(uri);
        }
        tab
    }

    /// chrome.windows.Window: the one window, or the one `id` stands for.
    pub(super) fn window_json(e: &Engine, id: Option<u64>, tabs: Option<Vec<Value>>) -> Value {
        let (width, height, _) = e.size;
        let mut window = json!({
            "id": id.unwrap_or(1),
            "focused": e.focused,
            "type": if id.is_some_and(|id| id >= 1000) { "popup" } else { "normal" },
            "state": "normal",
            "alwaysOnTop": false,
            "incognito": false,
            "left": 0,
            "top": 0,
            "width": width,
            "height": height,
        });
        if let Some(tabs) = tabs {
            window["tabs"] = json!(tabs);
        }
        window
    }

    /// webNavigation's frames of tab `tab`.
    pub(super) fn frames_json(&self, e: &Engine, ext: &str, tab: TabId) -> Vec<Value> {
        let mut frames: Vec<Value> = Vec::new();
        if let Some(entry) = e.tabs.iter().find(|t| t.id == tab) {
            frames.push(json!({"frameId": 0, "parentFrameId": -1, "tabId": tab, "url": entry.page.uri(), "processId": 0, "errorOccurred": false, "documentId": format!("main-{tab}"), "frameType": "outermost_frame", "documentLifecycle": "active"}));
        }
        for c in self
            .contexts
            .values()
            .filter(|c| c.ext == ext && c.tab == Some(tab) && c.frame_id != 0)
        {
            if frames
                .iter()
                .any(|f| f["frameId"].as_u64() == Some(u64::from(c.frame_id)))
            {
                continue;
            }
            frames.push(json!({"frameId": c.frame_id, "parentFrameId": 0, "tabId": tab, "url": c.url, "processId": 0, "errorOccurred": false, "documentId": c.public, "frameType": "sub_frame", "documentLifecycle": "active"}));
        }
        frames
    }

    /// Fires `chrome.<ns>.<event>` in every extension that has the permission
    /// for it, with the arguments `args` makes for that extension.
    fn fire_each(&mut self, ns: &str, event: &str, args: impl Fn(&Self, &str) -> Value) {
        let call = format!("{ns}.{event}");
        let may = |id: &String| {
            self.access(id)
                .is_some_and(|access| access.missing(&call).is_none())
        };
        let ids: Vec<String> = self
            .loaded
            .iter()
            .map(|l| l.id.clone())
            .filter(may)
            .collect();
        for id in ids {
            let args = args(self, &id);
            self.fire(&id, ns, event, args, false);
        }
    }

    pub(super) fn fire_all(&mut self, ns: &str, event: &str, args: &Value) {
        self.fire_each(ns, event, |_, _| args.clone());
    }

    /// Fires tabs.onUpdated for `entry`, whose load is at `status`.
    fn tab_updated(&mut self, e: &Engine, entry: &Entry, status: &str, changed: &[&str]) {
        self.fire_each("tabs", "onUpdated", |rt, ext| {
            let tab = rt.tab_json(ext, entry, e.active == Some(entry.id));
            let mut change = json!({"status": status});
            // Only what the tab itself was allowed to show.
            for key in changed {
                if let Some(value) = tab.get(key) {
                    change[key] = value.clone();
                }
            }
            json!([entry.id, change, tab])
        });
    }

    /// A load event in tab `id`.
    pub fn tab_load(&mut self, e: &Engine, id: TabId, event: u32) {
        let Some(entry) = e.tabs.iter().find(|t| t.id == id) else {
            return;
        };
        let url = entry.page.uri();
        let details = json!({"tabId": id, "url": url, "frameId": 0, "parentFrameId": -1, "timeStamp": now_ms(), "processId": 0, "documentLifecycle": "active", "frameType": "outermost_frame"});
        // The old document's contexts say `bye` as it goes, and the sweep
        // finds those that could not; dropping them here could drop the new
        // document's too, should this event come late.
        if event == WEBKIT_LOAD_STARTED {
            self.fire_all("webNavigation", "onBeforeNavigate", &json!([details]));
            self.tab_updated(e, entry, "loading", &["url"]);
        } else if event == WEBKIT_LOAD_COMMITTED {
            self.grants
                .arrived(id, entry.committed.address(&url).as_deref());
            let mut details = details;
            details["transitionType"] = json!("link");
            details["transitionQualifiers"] = json!([]);
            self.fire_all("webNavigation", "onCommitted", &json!([details]));
        } else if event == WEBKIT_LOAD_FINISHED {
            self.fire_all("webNavigation", "onDOMContentLoaded", &json!([details]));
            self.fire_all("webNavigation", "onCompleted", &json!([details]));
            self.tab_updated(e, entry, "complete", &["url", "title"]);
        }
    }

    /// A tab opened, closed or came to the front.
    pub(super) fn tab_change(&mut self, e: &Engine, change: TabChange) {
        match change {
            TabChange::Opened(id) => {
                let Some(entry) = e.tabs.iter().find(|t| t.id == id) else {
                    return;
                };
                self.managers
                    .insert(id, (entry.content.clone(), HashSet::new()));
                self.pages.insert(id, entry.page.clone());
                self.allow_accessible();
                self.ensure_world(id, "");
                for at in 0..self.loaded.len() {
                    self.install_into(id, at);
                }
                self.fire_each("tabs", "onCreated", |rt, ext| {
                    json!([rt.tab_json(ext, entry, false)])
                });
            }
            TabChange::Closed(id) => {
                self.managers.remove(&id);
                self.pages.remove(&id);
                self.drop_contexts(|c| c.tab == Some(id));
                self.grants.close(id);
                self.fire_all(
                    "tabs",
                    "onRemoved",
                    &json!([id, {"windowId": 1, "isWindowClosing": false}]),
                );
            }
            TabChange::Activated(id) => {
                self.fire_all(
                    "tabs",
                    "onActivated",
                    &json!([{"tabId": id, "windowId": 1}]),
                );
            }
        }
    }
}
