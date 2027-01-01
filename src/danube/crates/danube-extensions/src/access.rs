//! What an extension may reach and be told. Its manifest's permissions say,
//! those it calls optional among them (nobody is asked yet, so they count as
//! given), and so does the person, who opens one tab to an extension with
//! `activeTab` by pressing its button or shortcut there.

use super::grants::Grants;
use super::manifest::{is_pattern, Manifest};
use super::pattern::Pattern;
use danube_shared::TabId;

/// One extension's.
pub struct Access<'a> {
    id: &'a str,
    manifest: &'a Manifest,
    grants: &'a Grants,
}

impl<'a> Access<'a> {
    /// Chrome's words, which extensions compare with.
    pub const REFUSED: &'static str = "Cannot access contents of the page. Extension manifest must request permission to access the respective host.";

    #[must_use]
    pub fn new(id: &'a str, manifest: &'a Manifest, grants: &'a Grants) -> Self {
        Self {
            id,
            manifest,
            grants,
        }
    }

    /// Whether it may run code in the page at `url` in `tab` and read it. The
    /// pages its content scripts match do not count, and an extension's pages,
    /// its own too, are nobody's to reach this way.
    #[must_use]
    pub fn reaches(&self, tab: TabId, url: &str) -> bool {
        // `<all_urls>` has local files in it, as for content scripts.
        let file = url.starts_with("file://");
        let page = file || url.starts_with("http://") || url.starts_with("https://");
        let host =
            || self.manifest.allows_host(url) || (file && self.hosts().any(|h| h == "<all_urls>"));
        page && (host() || self.grants.covers(self.id, tab, url))
    }

    /// Whether it may be told that `tab` is at `url`, or what the page there
    /// is called.
    #[must_use]
    pub fn may_know(&self, tab: TabId, url: &str) -> bool {
        let own = url
            .strip_prefix("chrome-extension://")
            .and_then(|rest| rest.strip_prefix(self.id));
        self.manifest.has_permission("tabs")
            || own.is_some_and(|rest| rest.starts_with('/'))
            || self.reaches(tab, url)
    }

    /// The permission `call` (an API's function or event) needs and the
    /// extension does not have.
    #[must_use]
    pub fn missing(&self, call: &str) -> Option<&'static str> {
        // Manifest V2 has these as `tabs.executeScript` and so on, which ask
        // for the host alone.
        let v2 = self.manifest.raw["manifest_version"].as_u64() == Some(2);
        let needed = match call {
            "scripting.executeScript" | "scripting.insertCSS" | "scripting.removeCSS" if v2 => {
                return None
            }
            _ => match call.split('.').next() {
                Some("scripting") => "scripting",
                Some("webNavigation") => "webNavigation",
                Some("downloads") => "downloads",
                _ => return None,
            },
        };
        (!self.manifest.has_permission(needed)).then_some(needed)
    }

    /// Whether it may register a content script on `matches`: there are some,
    /// and every page they name is in a host permission.
    #[must_use]
    pub fn covers(&self, matches: &[String]) -> bool {
        let hosts: Vec<Pattern> = self.hosts().flat_map(|h| Pattern::pages(h)).collect();
        let covered = |pattern: &String| {
            let pages = Pattern::pages(pattern);
            !pages.is_empty()
                && pages
                    .iter()
                    .all(|page| hosts.iter().any(|host| page.is_inside(host)))
        };
        !matches.is_empty() && matches.iter().all(covered)
    }

    fn hosts(&self) -> impl Iterator<Item = &'a String> {
        let optional = self
            .manifest
            .optional_permissions
            .iter()
            .filter(|p| is_pattern(p));
        self.manifest.host_permissions.iter().chain(optional)
    }

    /// Whether `url` is a script to run in the page a tab has open rather than
    /// an address to go to. URLs drop the blanks and control characters that
    /// could hide it.
    #[must_use]
    pub fn is_script(url: &str) -> bool {
        let mut letters = url
            .chars()
            .filter(|c| !c.is_whitespace() && !c.is_control());
        "javascript:"
            .chars()
            .all(|c| letters.next().is_some_and(|l| l.eq_ignore_ascii_case(&c)))
    }
}

#[cfg(test)]
mod tests;
