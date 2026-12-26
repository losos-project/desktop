//! What an extension shows: notifications, its commands and its toolbar
//! button.

use serde_json::{json, Value};

use super::{done, unavailable, value, Answer};
use crate::{
    emit,
    runtime::{Context, Engine, Reply, Runtime},
};
use danube_shared::Event;

impl Runtime {
    /// chrome.notifications, commands and action.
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
                    let text = a(0)["text"].as_str().unwrap_or_default();
                    text.clone_into(&mut loaded.badge);
                }
                self.announce();
                done(reply)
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
                done(reply)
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
                done(reply)
            }
            "action.getPopup" => value(reply, json!(self.popup_path(&ext).unwrap_or_default())),
            "action.openPopup" => {
                self.open_popup(e, &ext);
                done(reply)
            }
            _ => unavailable(reply, method),
        }
    }
}
