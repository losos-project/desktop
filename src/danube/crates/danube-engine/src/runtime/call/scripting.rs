//! chrome.scripting: runtime/scripting.rs runs the code, and
//! runtime/registered.rs keeps the registered content scripts.

use serde_json::{json, Value};

use super::{done, fail, unavailable, value, Answer};
use crate::runtime::{Context, Engine, Reply, Runtime};

impl Runtime {
    /// chrome.scripting.
    pub(super) fn scripting_call(
        &mut self,
        e: &Engine,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let a = |n: usize| &args[n];
        let ext = ctx.ext.clone();
        match method {
            "scripting.executeScript" => {
                self.execute_script(e, ctx, a(0), reply);
                Answer::Later
            }
            "scripting.insertCSS" => {
                self.insert_css(e, ctx, a(0), reply);
                Answer::Later
            }
            "scripting.removeCSS" => done(reply),
            "scripting.registerContentScripts" | "scripting.updateContentScripts" => {
                let Some(list) = a(0).as_array() else {
                    return fail(reply, format!("{method} takes a list"));
                };
                match self.register_content_scripts(
                    &ext,
                    list,
                    method == "scripting.updateContentScripts",
                ) {
                    Ok(()) => done(reply),
                    Err(error) => fail(reply, error),
                }
            }
            "scripting.unregisterContentScripts" => {
                let ids: Vec<String> = match a(0)["ids"].as_array() {
                    Some(ids) => ids
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                    None => self
                        .loaded(&ext)
                        .map(|l| l.registered.keys().cloned().collect())
                        .unwrap_or_default(),
                };
                for id in ids {
                    self.unregister_content_script(&ext, &id);
                }
                done(reply)
            }
            "scripting.getRegisteredContentScripts" => {
                let ids: Option<Vec<&str>> = a(0)["ids"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).collect());
                let list: Vec<Value> = self
                    .loaded(&ext)
                    .map(|l| {
                        l.registered
                            .iter()
                            .filter(|(id, _)| {
                                ids.as_ref().is_none_or(|ids| ids.contains(&id.as_str()))
                            })
                            .map(|(_, (spec, _, _))| spec.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                value(reply, json!(list))
            }
            _ => unavailable(reply, method),
        }
    }
}
