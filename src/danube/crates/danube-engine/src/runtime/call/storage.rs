//! chrome.storage: reading and changing an area's items.

use serde_json::{json, Map, Value};

use super::{fail, unavailable, value, Answer};
use crate::runtime::{Context, Reply, Runtime};

impl Runtime {
    /// chrome.storage.
    pub(super) fn storage_call(
        &mut self,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let a = |n: usize| &args[n];
        let ext = ctx.ext.clone();
        match method {
            "storage.get" => {
                let area = a(0).as_str().unwrap_or("local").to_owned();
                let items = self.area(&ext, &area).items.clone();
                let out: Map<String, Value> = match a(1) {
                    Value::Null => items,
                    Value::String(key) => items
                        .get(key)
                        .map(|v| [(key.clone(), v.clone())].into_iter().collect())
                        .unwrap_or_default(),
                    Value::Array(keys) => keys
                        .iter()
                        .filter_map(Value::as_str)
                        .filter_map(|k| items.get(k).map(|v| (k.to_owned(), v.clone())))
                        .collect(),
                    Value::Object(defaults) => defaults
                        .iter()
                        .map(|(k, d)| (k.clone(), items.get(k).cloned().unwrap_or(d.clone())))
                        .collect(),
                    _ => Map::new(),
                };
                value(reply, Value::Object(out))
            }
            "storage.set" => {
                let area = a(0).as_str().unwrap_or("local").to_owned();
                let Value::Object(items) = a(1) else {
                    return fail(reply, "storage.set takes an object");
                };
                let mut changes = Map::new();
                {
                    let store = self.area(&ext, &area);
                    for (k, v) in items {
                        let old = store.items.insert(k.clone(), v.clone());
                        if old.as_ref() != Some(v) {
                            let mut change = json!({"newValue": v});
                            if let Some(old) = old {
                                change["oldValue"] = old;
                            }
                            changes.insert(k.clone(), change);
                        }
                    }
                    store.dirty = true;
                }
                self.storage_changed(&ext, &area, changes);
                Ok(Some(reply))
            }
            "storage.remove" => {
                let area = a(0).as_str().unwrap_or("local").to_owned();
                let keys: Vec<String> = match a(1) {
                    Value::String(s) => vec![s.clone()],
                    Value::Array(a) => a
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                    _ => Vec::new(),
                };
                let mut changes = Map::new();
                {
                    let store = self.area(&ext, &area);
                    for k in keys {
                        if let Some(old) = store.items.remove(&k) {
                            changes.insert(k, json!({"oldValue": old}));
                            store.dirty = true;
                        }
                    }
                }
                self.storage_changed(&ext, &area, changes);
                Ok(Some(reply))
            }
            "storage.clear" => {
                let area = a(0).as_str().unwrap_or("local").to_owned();
                let mut changes = Map::new();
                {
                    let store = self.area(&ext, &area);
                    for (k, old) in std::mem::take(&mut store.items) {
                        changes.insert(k, json!({"oldValue": old}));
                    }
                    store.dirty = true;
                }
                self.storage_changed(&ext, &area, changes);
                Ok(Some(reply))
            }
            "storage.getBytesInUse" => {
                let area = a(0).as_str().unwrap_or("local").to_owned();
                let items = &self.area(&ext, &area).items;
                let size: usize = match a(1) {
                    Value::String(k) => items.get(k).map_or(0, |v| k.len() + v.to_string().len()),
                    Value::Array(keys) => keys
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|k| items.get(k).map_or(0, |v| k.len() + v.to_string().len()))
                        .sum(),
                    _ => items
                        .iter()
                        .map(|(k, v)| k.len() + v.to_string().len())
                        .sum(),
                };
                value(reply, json!(size))
            }
            _ => unavailable(reply, method),
        }
    }
}
