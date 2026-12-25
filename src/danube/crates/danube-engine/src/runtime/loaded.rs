//! An extension as loaded: what it puts into the tabs, and taking that out
//! again when it is switched off, removed or installed anew.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;
use tracing::info;

use super::background::Queued;
use super::views::sandboxed;
use super::{Kind, Runtime, TabId};
use danube_extensions::{
    manifest::{self, Manifest},
    pattern::Pattern,
    store::Installed,
};
use danube_webkit::{self, Frames, UserScript, UserStyleSheet};

/// An extension as loaded: what was put where, to be taken out again.
pub(super) struct Loaded {
    pub(super) id: String,
    pub(super) dir: PathBuf,
    pub(super) manifest: Manifest,
    pub(super) messages: String,
    pub(super) world: String,
    /// What goes into every tab's content manager.
    pub(super) scripts: Vec<UserScript>,
    pub(super) sheets: Vec<UserStyleSheet>,
    /// chrome.scripting.registerContentScripts's, by their ids.
    pub(super) registered: BTreeMap<String, (Value, Vec<UserScript>, Vec<UserStyleSheet>)>,
    pub(super) background: Option<u64>,
    pub(super) offscreen: Option<u64>,
    /// The background has run its scripts, so it is listening.
    pub(super) ready: bool,
    /// Messages for the background sent before it was ready.
    pub(super) queued: Vec<Queued>,
    pub(super) badge: String,
    pub(super) title: Option<String>,
    pub(super) popup: Option<String>,
}

impl Runtime {
    pub(super) fn load_all(&mut self) {
        for installed in self.store.list(&self.lang) {
            if installed.enabled {
                self.load(installed);
            }
        }
        self.announce();
    }

    fn load(&mut self, installed: Installed) {
        let Installed {
            id, dir, manifest, ..
        } = installed;
        info!(extension = %id, name = %manifest.name, "loading an extension");
        self.secrets.make(&id);
        let messages =
            manifest::Locale::load(&dir, &self.lang, manifest.default_locale.as_deref()).json();
        let world = format!("ext-{id}");
        let mut loaded = Loaded {
            id: id.clone(),
            dir: dir.clone(),
            manifest,
            messages,
            world: world.clone(),
            scripts: Vec::new(),
            sheets: Vec::new(),
            registered: BTreeMap::new(),
            background: None,
            offscreen: None,
            ready: false,
            queued: Vec::new(),
            badge: String::new(),
            title: None,
            popup: None,
        };

        // The isolated world, wherever the extension may run a script: its
        // content scripts' pages, and any page its host permissions let
        // chrome.scripting reach.
        let mut hosts = loaded.manifest.host_permissions.clone();
        hosts.extend(loaded.manifest.content_script_patterns());
        hosts.extend(
            loaded
                .manifest
                .optional_permissions
                .iter()
                .filter(|p| manifest::is_pattern(p))
                .cloned(),
        );
        // api.js goes first: WebKit runs a world's scripts in the order
        // they were added.
        let allow = Pattern::for_webkit(&hosts);
        if !allow.is_empty() {
            let api = self.api_source(&loaded, Kind::Content);
            let script = UserScript::new(&api, Frames::All, true, Some(&world), &allow, &[]);
            loaded.scripts.push(script);
        }
        // The page's own world, on the extension's origin only, and not
        // in its sandboxed pages, which Chrome gives no extension API.
        let origin = vec![format!("chrome-extension://{id}/*")];
        let api = self.api_source(&loaded, Kind::Tab);
        let script = UserScript::new(
            &api,
            Frames::All,
            true,
            None,
            &origin,
            &sandboxed(&id, &loaded.manifest),
        );
        loaded.scripts.push(script);

        for cs in loaded.manifest.content_scripts.clone() {
            let (scripts, sheets) = self.content_script(&loaded, &cs, None);
            loaded.scripts.extend(scripts);
            loaded.sheets.extend(sheets);
        }

        self.loaded.push(loaded);
        self.allow_accessible();
        let at = self.loaded.len() - 1;
        let tabs: Vec<TabId> = self.managers.keys().copied().collect();
        for tab in tabs {
            self.install_into(tab, at);
        }
        self.start_background(&id);
    }

    fn unload(&mut self, id: &str) {
        let Some(at) = self.loaded.iter().position(|l| l.id == id) else {
            return;
        };
        info!(extension = %id, "unloading an extension");
        self.flush_storage();
        let loaded = self.loaded.remove(at);
        self.allow_accessible();
        self.remove_everywhere(&loaded.scripts, &loaded.sheets);
        for (_, scripts, sheets) in loaded.registered.values() {
            self.remove_everywhere(scripts, sheets);
        }
        let serials: Vec<u64> = self
            .views
            .iter()
            .filter(|v| v.ext == id)
            .map(|v| v.serial)
            .collect();
        for serial in serials {
            self.close_view(serial);
        }
        self.drop_contexts(|c| c.ext == id);
        self.grants.unload(id);
        let alarms: Vec<(String, String)> =
            self.alarms.keys().filter(|k| k.0 == id).cloned().collect();
        for key in alarms {
            if let Some(alarm) = self.alarms.remove(&key) {
                danube_webkit::source_remove(alarm.source);
            }
        }
        self.storage.retain(|k, _| k.0 != id);
        for queued in loaded.queued {
            if let Queued::Message { id, .. } = queued {
                self.settle(id, None);
            }
        }
    }

    /// Loads, unloads or reloads what the store says: everything when
    /// `which` is `None`, else that one extension.
    pub(super) fn reload(&mut self, which: Option<&str>) {
        let ids: Vec<String> = match which {
            Some(id) => vec![id.to_owned()],
            None => {
                let mut ids: Vec<String> = self.loaded.iter().map(|l| l.id.clone()).collect();
                ids.extend(self.store.list(&self.lang).into_iter().map(|i| i.id));
                ids.sort();
                ids.dedup();
                ids
            }
        };
        for id in ids {
            self.unload(&id);
            if let Some(installed) = self.store.list(&self.lang).into_iter().find(|i| i.id == id) {
                if installed.enabled {
                    self.load(installed);
                }
            }
        }
        self.announce();
    }
}
