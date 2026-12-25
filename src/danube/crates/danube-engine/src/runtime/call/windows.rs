//! chrome.windows. Danube has one window, so a window made by an extension
//! is a tab whose window id is 1000 more than its own.

use serde_json::{json, Value};

use super::{done, fail, unavailable, value, Answer};
use crate::runtime::{Context, Engine, Reply, Runtime};

impl Runtime {
    /// chrome.windows.
    pub(super) fn windows_call(
        &self,
        e: &mut Engine,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let a = |n: usize| &args[n];
        let ext = ctx.ext.clone();
        match method {
            "windows.get" | "windows.getCurrent" => {
                let own = a(0).as_u64().filter(|id| *id >= 1000);
                let populate = a(0)["populate"]
                    .as_bool()
                    .or(a(1)["populate"].as_bool())
                    .unwrap_or(false);
                let tabs = populate.then(|| {
                    e.tabs
                        .iter()
                        .map(|t| self.tab_json(&ext, t, e.active == Some(t.id)))
                        .collect()
                });
                match own {
                    Some(id) => {
                        let tab = id - 1000;
                        let Some(entry) = e.tabs.iter().find(|t| t.id == tab) else {
                            return fail(reply, format!("No tab with id: {tab}."));
                        };
                        value(
                            reply,
                            Self::window_json(
                                e,
                                Some(id),
                                populate.then(|| {
                                    vec![self.tab_json(&ext, entry, e.active == Some(tab))]
                                }),
                            ),
                        )
                    }
                    None => value(reply, Self::window_json(e, None, tabs)),
                }
            }
            "windows.getAll" => {
                let populate = a(0)["populate"].as_bool().unwrap_or(false);
                let tabs = populate.then(|| {
                    e.tabs
                        .iter()
                        .map(|t| self.tab_json(&ext, t, e.active == Some(t.id)))
                        .collect()
                });
                value(reply, json!([Self::window_json(e, None, tabs)]))
            }
            "windows.update" => {
                let id = a(0).as_u64().unwrap_or(1);
                if id >= 1000 && a(1)["focused"].as_bool() == Some(true) {
                    e.activate(id - 1000);
                }
                value(reply, Self::window_json(e, Some(id), None))
            }
            "windows.remove" => {
                if let Some(id) = a(0).as_u64().filter(|id| *id >= 1000) {
                    e.close(id - 1000);
                }
                done(reply)
            }
            _ => unavailable(reply, method),
        }
    }
}
