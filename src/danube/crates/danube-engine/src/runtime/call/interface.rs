//! What an extension shows and is woken by: alarms, notifications, its
//! commands and its toolbar button.

use serde_json::{json, Value};

use super::{unavailable, value, Answer};
use crate::{
    emit,
    runtime::alarms::alarm_json,
    runtime::{now_ms, Context, Engine, Reply, Runtime},
};
use danube_shared::Event;

impl Runtime {
    /// chrome.alarms, notifications, commands and action.
    pub(super) fn interface_call(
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
            "alarms.create" => {
                let name = a(0).as_str().unwrap_or_default().to_owned();
                let info = a(1);
                let now = now_ms();
                let when = info["when"].as_f64().unwrap_or_else(|| {
                    now + info["delayInMinutes"]
                        .as_f64()
                        .unwrap_or_else(|| info["periodInMinutes"].as_f64().unwrap_or(0.0))
                        * 60_000.0
                });
                let period = info["periodInMinutes"].as_f64();
                self.create_alarm(&ext, name, when, period);
                Ok(Some(reply))
            }
            "alarms.get" => {
                let name = a(0).as_str().unwrap_or_default();
                value(
                    reply,
                    self.alarms
                        .get(&(ext.clone(), name.to_owned()))
                        .map_or(Value::Null, |al| alarm_json(name, al)),
                )
            }
            "alarms.getAll" => {
                let list: Vec<Value> = self
                    .alarms
                    .iter()
                    .filter(|(k, _)| k.0 == ext)
                    .map(|(k, al)| alarm_json(&k.1, al))
                    .collect();
                value(reply, json!(list))
            }
            "alarms.clear" => {
                let name = a(0).as_str().unwrap_or_default().to_owned();
                let had = self
                    .alarms
                    .remove(&(ext.clone(), name))
                    .map(|al| danube_webkit::source_remove(al.source))
                    .is_some();
                value(reply, json!(had))
            }
            "alarms.clearAll" => {
                let keys: Vec<(String, String)> =
                    self.alarms.keys().filter(|k| k.0 == ext).cloned().collect();
                let had = !keys.is_empty();
                for key in keys {
                    if let Some(al) = self.alarms.remove(&key) {
                        danube_webkit::source_remove(al.source);
                    }
                }
                value(reply, json!(had))
            }
            "notifications.create" => {
                let options = a(1);
                let id = match a(0).as_str() {
                    Some(id) if !id.is_empty() => id.to_owned(),
                    _ => {
                        self.next_notification += 1;
                        format!("danube-{}", self.next_notification)
                    }
                };
                let title = options["title"].as_str().unwrap_or_default();
                let text = options["message"].as_str().unwrap_or_default();
                let name = self
                    .loaded(&ext)
                    .map(|l| l.manifest.name.clone())
                    .unwrap_or_default();
                emit(Event::Notice(if title.is_empty() {
                    format!("{name}: {text}")
                } else {
                    format!("{title}: {text}")
                }));
                value(reply, json!(id))
            }
            "commands.getAll" => {
                let list: Vec<Value> = self
                    .loaded(&ext)
                    .map(|l| l.manifest.commands.iter().map(|c| json!({"name": c.name, "description": c.description, "shortcut": c.key.clone().unwrap_or_default()})).collect())
                    .unwrap_or_default();
                value(reply, json!(list))
            }
            "action.setBadgeText" => {
                if let Some(loaded) = self.loaded_mut(&ext) {
                    loaded.badge = a(0)["text"].as_str().unwrap_or_default().to_owned();
                }
                self.announce();
                Ok(Some(reply))
            }
            "action.getBadgeText" => value(
                reply,
                json!(self
                    .loaded(&ext)
                    .map(|l| l.badge.clone())
                    .unwrap_or_default()),
            ),
            "action.setTitle" => {
                if let Some(loaded) = self.loaded_mut(&ext) {
                    loaded.title = a(0)["title"].as_str().map(str::to_owned);
                }
                self.announce();
                Ok(Some(reply))
            }
            "action.getTitle" => value(
                reply,
                json!(self.loaded(&ext).map(|l| l
                    .title
                    .clone()
                    .or_else(|| l.manifest.action.as_ref().map(|a| a.title.clone()))
                    .unwrap_or_default())),
            ),
            "action.setPopup" => {
                if let Some(loaded) = self.loaded_mut(&ext) {
                    loaded.popup = a(0)["popup"].as_str().map(str::to_owned);
                }
                Ok(Some(reply))
            }
            "action.getPopup" => value(reply, json!(self.popup_path(&ext).unwrap_or_default())),
            "action.openPopup" => {
                self.open_popup(e, &ext);
                Ok(Some(reply))
            }
            _ => unavailable(reply, method),
        }
    }
}
