//! api.js, the script that gives an extension `chrome.*`, put together from
//! its parts and configured for one extension in one kind of context.

use serde_json::{json, Map, Value};

use super::{Kind, Loaded, Runtime};
use crate::extensions::manifest::Background;

/// One script in one closure, cut by subject: context.js opens the closure
/// and pump.js closes it. Each part uses the names of the parts before it,
/// so the order is the order they run in.
pub(super) const API: &str = concat!(
    include_str!("../api/context.js"),
    include_str!("../api/events.js"),
    include_str!("../api/messaging.js"),
    include_str!("../api/storage.js"),
    include_str!("../api/tabs.js"),
    include_str!("../api/interface.js"),
    include_str!("../api/pages.js"),
    include_str!("../api/browser.js"),
    include_str!("../api/namespace.js"),
    include_str!("../api/deliver.js"),
    include_str!("../api/service_worker.js"),
    include_str!("../api/pump.js"),
);

/// The User-Agent an extension's pages and content scripts see: Chrome's,
/// since that is the browser whose paths extensions test, and whose API
/// this runtime provides.
pub(super) const CHROME_UA: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

impl Runtime {
    /// api.js configured for one extension in one kind of context.
    pub(super) fn api_source(&self, loaded: &Loaded, kind: Kind) -> String {
        let service_worker = matches!(
            loaded.manifest.background,
            Some(Background::ServiceWorker { .. })
        );
        let config = json!({
            "id": loaded.id,
            "manifest": loaded.manifest.raw,
            "messages": serde_json::from_str::<Value>(&loaded.messages).unwrap_or(Value::Object(Map::new())),
            "secret": if kind == Kind::Content { "" } else { self.secrets.of(&loaded.id) },
            "world": if kind == Kind::Content { loaded.world.as_str() } else { "" },
            "kind": kind.name(),
            "lang": self.lang,
            "platform": {"os": "linux", "arch": "x86-64", "nacl_arch": "x86-64"},
            "ua": CHROME_UA,
            "version": env!("CARGO_PKG_VERSION"),
            "serviceWorker": service_worker,
        });
        API.replace("__DANUBE_CONFIG__", &config.to_string())
    }
}
