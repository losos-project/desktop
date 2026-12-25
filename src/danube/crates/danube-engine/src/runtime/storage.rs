//! chrome.storage's areas, kept as JSON files, one for each area of each
//! extension.

use std::path::PathBuf;

use serde_json::{json, Map, Value};
use tracing::warn;

use super::{with, Runtime};
use crate::try_with;

/// One storage area's items, written back a moment after they change.
pub(super) struct Area {
    pub(super) items: Map<String, Value>,
    path: Option<PathBuf>,
    pub(super) dirty: bool,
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
        self.fire(ext, "storage", "onChanged", json!([changes, area]), true);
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
