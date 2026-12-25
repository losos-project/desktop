//! Tabs a person opened to an extension with `activeTab`: pressing its
//! button or shortcut lets it into that tab, until the tab goes to another
//! site.

use std::collections::HashMap;

use super::manifest::Manifest;
use crate::config;
use crate::shared::TabId;

/// The site each extension was let into, by the extension's id and the tab.
#[derive(Default)]
pub(super) struct Grants(HashMap<(String, TabId), String>);

impl Grants {
    /// The person used extension `ext` in `tab`, whose page is at `address`.
    pub(super) fn give(&mut self, ext: &str, manifest: &Manifest, tab: TabId, address: &str) {
        let origin = config::origin(address).filter(|_| manifest.has_permission("activeTab"));
        if let Some(origin) = origin {
            self.0.insert((ext.to_owned(), tab), origin);
        }
    }

    /// Whether `ext` was let into `tab` at the site `url` is of.
    pub(super) fn covers(&self, ext: &str, tab: TabId, url: &str) -> bool {
        let given = self.0.get(&(ext.to_owned(), tab));
        given.is_some() && given == config::origin(url).as_ref()
    }

    /// `tab` has a page at `address` now, or one it is not certain about.
    pub(super) fn arrived(&mut self, tab: TabId, address: Option<&str>) {
        let origin = address.and_then(config::origin);
        self.0.retain(|(_, t), given| *t != tab || origin.as_ref() == Some(given));
    }

    pub(super) fn close(&mut self, tab: TabId) {
        self.0.retain(|(_, t), _| *t != tab);
    }

    pub(super) fn unload(&mut self, ext: &str) {
        self.0.retain(|(e, _), _| e != ext);
    }
}
