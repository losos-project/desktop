//! chrome.storage's areas, kept as JSON files, one for each area of each
//! extension.

use std::path::PathBuf;

use serde_json::{json, Map, Value};
use tracing::warn;

use super::{with, Runtime};
use crate::try_with;
use danube_extensions::manifest::strings;

/// One storage area's items, written back a moment after they change.
pub(super) struct Area {
    pub(super) items: Map<String, Value>,
    path: Option<PathBuf>,
    pub(super) dirty: bool,
}

impl Area {
    /// The items `wanted` names as `storage.get` takes them: every one, a
    /// key, a list of keys, or an object of keys with their defaults.
    pub(super) fn read(&self, wanted: &Value) -> Map<String, Value> {
        let item = |key: &String| Some((key.clone(), self.items.get(key)?.clone()));
        match wanted {
            Value::Null => self.items.clone(),
            Value::String(key) => item(key).into_iter().collect(),
            Value::Array(_) => strings(wanted).iter().filter_map(item).collect(),
            Value::Object(defaults) => defaults
                .iter()
                .map(|(key, default)| item(key).unwrap_or_else(|| (key.clone(), default.clone())))
                .collect(),
            _ => Map::new(),
        }
    }

    /// Keeps `items`; what that changed, as `storage.onChanged` tells it.
    pub(super) fn set(&mut self, items: &Map<String, Value>) -> Map<String, Value> {
        let mut changes = Map::new();
        for (key, value) in items {
            let old = self.items.insert(key.clone(), value.clone());
            if old.as_ref() != Some(value) {
                let mut change = json!({"newValue": value});
                if let Some(old) = old {
                    change["oldValue"] = old;
                }
                changes.insert(key.clone(), change);
            }
        }
        self.dirty = true;
        changes
    }

    /// Removes a key or a list of keys; what that changed.
    pub(super) fn remove(&mut self, keys: &Value) -> Map<String, Value> {
        let mut changes = Map::new();
        for key in one_or_more(keys) {
            if let Some(old) = self.items.remove(&key) {
                changes.insert(key, json!({"oldValue": old}));
                self.dirty = true;
            }
        }
        changes
    }

    /// Removes every item; what that changed.
    pub(super) fn clear(&mut self) -> Map<String, Value> {
        self.dirty = true;
        std::mem::take(&mut self.items)
            .into_iter()
            .map(|(key, old)| (key, json!({"oldValue": old})))
            .collect()
    }

    /// How many bytes a key, a list of keys or, for anything else, every
    /// item takes.
    pub(super) fn bytes(&self, keys: &Value) -> usize {
        let size = |(key, value): (&String, &Value)| key.len() + value.to_string().len();
        match keys {
            Value::String(_) | Value::Array(_) => one_or_more(keys)
                .iter()
                .filter_map(|key| self.items.get_key_value(key))
                .map(size)
                .sum(),
            _ => self.items.iter().map(size).sum(),
        }
    }
}

/// A string, or a list of them.
fn one_or_more(value: &Value) -> Vec<String> {
    match value {
        Value::String(one) => vec![one.clone()],
        _ => strings(value),
    }
}

impl Runtime {
    pub(super) fn area(&mut self, ext: &str, area: &str) -> &mut Area {
        let key = (ext.to_owned(), area.to_owned());
        if !self.storage.contains_key(&key) {
            let path = match area {
                // Nothing to sync with: `sync` is a second local file.
                "local" | "sync" => Some(self.data.join(ext).join(format!("{area}.json"))),
                _ => None,
            };
            let items = path
                .as_ref()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|v| match v {
                    Value::Object(m) => Some(m),
                    _ => None,
                })
                .unwrap_or_default();
            self.storage.insert(
                key.clone(),
                Area {
                    items,
                    path,
                    dirty: false,
                },
            );
        }
        self.storage.get_mut(&key).expect("just inserted")
    }

    pub(super) fn storage_changed(&mut self, ext: &str, area: &str, changes: Map<String, Value>) {
        if changes.is_empty() {
            return;
        }
        self.fire(
            ext,
            "storage",
            "onChanged",
            json!([Value::Object(changes), area]),
            true,
        );
        // Writes coalesce: a page sets several keys in a row.
        if self.flush_source.is_none() {
            self.flush_source = Some(danube_webkit::timeout_add(200, || {
                try_with(|e| {
                    with(e, |rt, _| {
                        rt.flush_source = None;
                        rt.flush_storage();
                    })
                });
                false
            }));
        }
    }

    /// Writes every changed area now.
    pub fn flush_storage(&mut self) {
        for area in self.storage.values_mut() {
            if !area.dirty {
                continue;
            }
            area.dirty = false;
            let Some(path) = &area.path else { continue };
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let temp = path.with_extension("json.tmp");
            let text = Value::Object(area.items.clone()).to_string();
            if std::fs::write(&temp, text)
                .and_then(|()| std::fs::rename(&temp, path))
                .is_err()
            {
                warn!(path = %path.display(), "cannot write an extension's storage");
            }
        }
    }
}

#[cfg(test)]
mod tests;
