//! An extension's `manifest.json`, read as Chrome and Firefox read it:
//! Manifest V2 and V3, `__MSG_name__` strings from `_locales`, and the
//! parts the runtime acts on (content scripts, the background, the
//! action, the options page, web-accessible resources, the content
//! security policy, commands and permissions). Everything else stays in
//! `raw`, which `chrome.runtime.getManifest()` hands the extension whole.
//!
//! Match patterns are kept as written; [`webkit_patterns`] turns them into
//! what WebKit's user script lists take, and [`pattern_matches`] decides
//! them here for web-accessible resources and host permissions.

use serde_json::Value;
use sha2::{Digest, Sha256};

mod locale;
mod parse;
mod parts;
mod patterns;
#[cfg(test)]
mod tests;

pub use locale::Locale;
pub use parse::strings;
pub use patterns::{glob_matches, is_pattern, pattern_matches, webkit_patterns};
pub(super) use patterns::{split_pattern, without_port};

/// What the manifest could not be read as.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read manifest.json: {0}")]
    Read(#[from] std::io::Error),
    #[error("manifest.json is not JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("manifest.json has no name")]
    NoName,
    #[error("manifest_version {0} is not 2 or 3")]
    Version(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContentScript {
    pub matches: Vec<String>,
    pub exclude_matches: Vec<String>,
    pub js: Vec<String>,
    pub css: Vec<String>,
    /// `document_start`, else at the end (`document_end` and
    /// `document_idle` alike).
    pub at_start: bool,
    pub all_frames: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Background {
    /// Manifest V2 scripts, run in a page made for them.
    Scripts(Vec<String>),
    /// A Manifest V2 page of the extension's own.
    Page(String),
    /// A Manifest V3 service worker, run in a page made for it; `module`
    /// loads it as an ES module.
    ServiceWorker { path: String, module: bool },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Action {
    pub title: String,
    pub popup: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Accessible {
    pub resources: Vec<String>,
    pub matches: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub name: String,
    /// `Ctrl+Shift+L` and the like, as the manifest suggests it.
    pub key: Option<String>,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct Manifest {
    pub raw: Value,
    pub name: String,
    pub version: String,
    pub default_locale: Option<String>,
    pub permissions: Vec<String>,
    pub optional_permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    pub content_scripts: Vec<ContentScript>,
    pub background: Option<Background>,
    pub action: Option<Action>,
    pub options_page: Option<String>,
    pub accessible: Vec<Accessible>,
    /// The content security policy the extension's pages are served
    /// with.
    pub csp: String,
    /// The policy and the pages the manifest sandboxes.
    pub sandbox_csp: String,
    pub sandbox_pages: Vec<String>,
    pub commands: Vec<Command>,
    pub key: Option<String>,
}

impl Manifest {
    /// The extension's id, as Chrome would give it: from its public key
    /// when the manifest carries one, so an extension keeps the id it has
    /// elsewhere; from its name otherwise.
    pub fn id(&self) -> String {
        let digest = match self.key.as_deref().and_then(base64_decode) {
            Some(key) => Sha256::digest(&key),
            None => Sha256::digest(self.name.as_bytes()),
        };
        // Chrome's "mpdecimal": the first 128 bits as hex, with each digit
        // moved to a-p so that the id is never mistaken for a number.
        digest[..16]
            .iter()
            .flat_map(|b| [b >> 4, b & 15])
            .map(|n| (b'a' + n) as char)
            .collect()
    }

    /// Whether `path` is one of the manifest's sandboxed pages.
    #[must_use]
    pub fn is_sandboxed(&self, path: &str) -> bool {
        self.sandbox_pages
            .iter()
            .any(|p| p.trim_start_matches('/') == path)
    }

    /// Whether the extension asked for `permission` (`tabs`, `storage`,
    /// ...), as required or optional.
    #[must_use]
    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
            || self.optional_permissions.iter().any(|p| p == permission)
    }

    /// Whether the extension may reach `url` from its own pages: a host
    /// permission matches it.
    #[must_use]
    pub fn allows_host(&self, url: &str) -> bool {
        self.host_permissions
            .iter()
            .chain(self.optional_permissions.iter().filter(|p| is_pattern(p)))
            .any(|p| pattern_matches(p, url))
    }

    /// Whether a page at `page_url` may load the extension's `path`
    /// (`web_accessible_resources`); the extension's own pages always may.
    #[must_use]
    pub fn is_accessible(&self, path: &str, page_url: &str) -> bool {
        self.accessible.iter().any(|entry| {
            entry.resources.iter().any(|r| glob_matches(r, path))
                && entry.matches.iter().any(|m| pattern_matches(m, page_url))
        })
    }

    /// Every path glob `web_accessible_resources` names, for any page.
    pub fn accessible_resources(&self) -> impl Iterator<Item = &str> {
        self.accessible
            .iter()
            .flat_map(|entry| entry.resources.iter().map(String::as_str))
    }

    /// Every match pattern the content scripts cover, which the isolated
    /// world's api.js is injected on.
    #[must_use]
    pub fn content_script_patterns(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for cs in &self.content_scripts {
            for m in &cs.matches {
                if !out.contains(m) {
                    out.push(m.clone());
                }
            }
        }
        out
    }
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(s.trim())
        .ok()
}
