//! Manifests the tests are run against.

use serde_json::{json, Value};

use crate::manifest::{Locale, Manifest};

/// The extensions Danube is made to work with, as far as their manifests
/// matter here, and one with nothing.
pub(super) struct Known;

impl Known {
    pub(super) fn bitwarden() -> Manifest {
        Self::read(json!({"manifest_version": 3,
            "permissions": ["activeTab", "alarms", "scripting", "storage", "tabs", "webNavigation"],
            "host_permissions": ["https://*/*", "http://*/*"]}))
    }

    pub(super) fn ublock_lite() -> Manifest {
        Self::read(
            json!({"manifest_version": 3, "permissions": ["activeTab", "scripting", "storage"],
            "host_permissions": ["<all_urls>"]}),
        )
    }

    pub(super) fn ublock() -> Manifest {
        Self::read(
            json!({"manifest_version": 2, "permissions": ["tabs", "webNavigation", "<all_urls>"]}),
        )
    }

    /// Content scripts everywhere, and otherwise only the button.
    pub(super) fn button() -> Manifest {
        Self::read(json!({"manifest_version": 3, "permissions": ["activeTab"],
            "content_scripts": [{"matches": ["<all_urls>"], "js": ["a.js"]}]}))
    }

    pub(super) fn one_site() -> Manifest {
        Self::read(json!({"manifest_version": 3, "permissions": ["scripting"],
            "host_permissions": ["*://*.a.example/*", "chrome-extension://*/*"]}))
    }

    fn read(mut raw: Value) -> Manifest {
        raw["name"] = json!("T");
        Manifest::parse(raw, &Locale::default(), None).unwrap()
    }
}
