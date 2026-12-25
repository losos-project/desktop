//! The extension's button and shortcuts: what the window lists for each
//! extension, and what a press does.

use serde_json::{json, Value};

use super::{Engine, Runtime};
use crate::emit;
use danube_shared::{Event, ExtensionInfo, Shortcut};

impl Runtime {
    /// The window's and derisk's list of extensions.
    pub fn info(&self) -> Vec<ExtensionInfo> {
        let mut list: Vec<ExtensionInfo> = self
            .store
            .list(&self.lang)
            .into_iter()
            .map(|installed| {
                let loaded = self.loaded.iter().find(|l| l.id == installed.id);
                let action = installed.manifest.action.as_ref();
                let mut title = loaded
                    .and_then(|l| l.title.clone())
                    .or_else(|| action.map(|a| a.title.clone()).filter(|t| !t.is_empty()))
                    .unwrap_or_else(|| installed.manifest.name.clone());
                if let Some(badge) = loaded.map(|l| l.badge.as_str()).filter(|b| !b.is_empty()) {
                    title = format!("{title} ({badge})");
                }
                ExtensionInfo {
                    id: installed.id.clone(),
                    name: installed.manifest.name.clone(),
                    enabled: installed.enabled && loaded.is_some(),
                    title,
                    options: installed.manifest.options_page.is_some(),
                    commands: installed
                        .manifest
                        .commands
                        .iter()
                        .map(|c| Shortcut {
                            name: c.name.clone(),
                            key: c.key.clone(),
                        })
                        .collect(),
                }
            })
            .collect();
        list.sort_by_key(|x| x.name.to_lowercase());
        list
    }

    pub(super) fn announce(&self) {
        emit(Event::Extensions(self.info()));
    }

    pub(super) fn open_options(&mut self, e: &mut Engine, ext: &str) {
        let Some(page) = self
            .loaded(ext)
            .and_then(|l| l.manifest.options_page.clone())
        else {
            return;
        };
        let url = self.absolute(ext, &page);
        if let Some(entry) = e.tabs.iter().find(|t| t.page.uri() == url) {
            let id = entry.id;
            e.activate(id);
            return;
        }
        let id = e.open(Some(&url), None);
        e.activate(id);
    }

    /// The person pressed the extension's button or shortcut, which lets it
    /// into the page in front of them if it has `activeTab`. An extension that
    /// opens its own popup is let into nothing.
    pub(super) fn pressed(&mut self, e: &Engine, ext: &str) {
        let Some(entry) = e.tabs.iter().find(|t| e.active == Some(t.id)) else {
            return;
        };
        let Some(address) = entry.committed.address(&entry.page.uri()) else {
            return;
        };
        if let Some(loaded) = self.loaded.iter().find(|l| l.id == ext) {
            self.grants.give(ext, &loaded.manifest, entry.id, &address);
        }
    }

    /// The toolbar button was pressed: the popup opens, or onClicked fires.
    pub(super) fn action(&mut self, e: &mut Engine, ext: &str) {
        if self.popup_path(ext).is_some() {
            self.open_popup(e, ext);
        } else {
            let tab = e
                .active
                .and_then(|id| e.tabs.iter().find(|t| t.id == id))
                .map(|t| self.tab_json(ext, t, true))
                .unwrap_or(Value::Null);
            let item = json!({"t": "command", "name": "_execute_action", "tab": tab});
            self.tell_pages(ext, &item);
        }
    }

    pub(super) fn shortcut(&mut self, e: &mut Engine, ext: &str, command: &str) {
        if command == "_execute_action"
            || command == "_execute_browser_action"
            || command == "_execute_page_action"
        {
            self.action(e, ext);
            return;
        }
        let tab = e
            .active
            .and_then(|id| e.tabs.iter().find(|t| t.id == id))
            .map(|t| self.tab_json(ext, t, true))
            .unwrap_or(Value::Null);
        let item = json!({"t": "command", "name": command, "tab": tab});
        self.tell_pages(ext, &item);
    }
}
