//! chrome.alarms: setting, listing and clearing the timers an extension is
//! woken by.

use serde_json::{json, Value};

use super::{done, unavailable, value, Answer};
use crate::runtime::{alarms::alarm_json, now_ms, Context, Reply, Runtime};

impl Runtime {
    /// chrome.alarms.
    pub(super) fn alarms_call(
        &mut self,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let a = |n: usize| &args[n];
        let ext = ctx.ext.clone();
        match method {
            "alarms.create" => {
                let name = a(0).as_str().unwrap_or_default();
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
                done(reply)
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
            _ => unavailable(reply, method),
        }
    }
}
