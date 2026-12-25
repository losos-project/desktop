//! What extensions put into the tabs' pages: their worlds, content scripts
//! and style sheets.

use tracing::warn;

use super::enter::message;
use super::{Loaded, Runtime, TabId};
use crate::runtime::context::Origin;
use danube_extensions::{
    manifest::{self, webkit_patterns},
    pattern::Pattern,
    store,
};
use danube_webkit::{Frames, UserScript, UserStyleSheet};

impl Runtime {
    /// Registers the script message handler in `world` on the tabs'
    /// content manager, once per world: a registration cannot be taken
    /// back, and a second one of the same name is refused.
    /// Gives tab `tab`'s content manager the script message handler in
    /// `world` ("" for the page's own), once.
    pub(super) fn ensure_world(&mut self, tab: TabId, world: &str) {
        let Some((manager, worlds)) = self.managers.get_mut(&tab) else {
            return;
        };
        if !worlds.insert(world.to_owned()) {
            return;
        }
        let name = (!world.is_empty()).then_some(world);
        let world = world.to_owned();
        manager.register_message_handler("danube", name, move |text, reply| {
            let origin = if world.is_empty() {
                Origin::Tab(tab)
            } else {
                Origin::Content(tab, world.clone())
            };
            message(origin, text, reply);
        });
    }

    /// Puts what `loaded` adds to pages into tab `tab`.
    pub(super) fn install_into(&mut self, tab: TabId, at: usize) {
        let world = self.loaded[at].world.clone();
        self.ensure_world(tab, "");
        self.ensure_world(tab, &world);
        let Some((manager, _)) = self.managers.get(&tab) else {
            return;
        };
        let loaded = &self.loaded[at];
        let registered = loaded
            .registered
            .values()
            .flat_map(|(_, scripts, _)| scripts);
        for script in loaded.scripts.iter().chain(registered) {
            manager.add_script(script);
        }
        let registered = loaded.registered.values().flat_map(|(_, _, sheets)| sheets);
        for sheet in loaded.sheets.iter().chain(registered) {
            manager.add_style_sheet(sheet);
        }
    }

    /// Adds scripts and style sheets to every tab.
    pub(super) fn add_everywhere(&mut self, scripts: &[UserScript], sheets: &[UserStyleSheet]) {
        for (manager, _) in self.managers.values() {
            for script in scripts {
                manager.add_script(script);
            }
            for sheet in sheets {
                manager.add_style_sheet(sheet);
            }
        }
    }

    pub(super) fn remove_everywhere(&mut self, scripts: &[UserScript], sheets: &[UserStyleSheet]) {
        for (manager, _) in self.managers.values() {
            for script in scripts {
                manager.remove_script(script);
            }
            for sheet in sheets {
                manager.remove_style_sheet(sheet);
            }
        }
    }

    /// One content script entry as user scripts and style sheets, for the
    /// caller to add to the tabs. `main_world` runs the scripts in the
    /// page's own world instead (chrome.scripting's "MAIN").
    pub(super) fn content_script(
        &self,
        loaded: &Loaded,
        cs: &manifest::ContentScript,
        main_world: Option<bool>,
    ) -> (Vec<UserScript>, Vec<UserStyleSheet>) {
        let allow = Pattern::for_webkit(&cs.matches);
        if allow.is_empty() {
            // WebKit takes an empty list for every page there is.
            warn!(extension = %loaded.id, matches = ?cs.matches, "a content script names no web page");
            return (Vec::new(), Vec::new());
        }
        let block = webkit_patterns(&cs.exclude_matches);
        let frames = if cs.all_frames {
            Frames::All
        } else {
            Frames::Top
        };
        let world = if main_world == Some(true) {
            None
        } else {
            Some(loaded.world.as_str())
        };
        let mut scripts = Vec::new();
        let mut sheets = Vec::new();
        for file in &cs.js {
            let Some(path) = store::contained(&loaded.dir, file) else {
                warn!(extension = %loaded.id, file, "a content script is outside the extension");
                continue;
            };
            let Ok(mut source) = std::fs::read_to_string(&path) else {
                warn!(extension = %loaded.id, file, "a content script is missing");
                continue;
            };
            // A source map comment would point WebKit at a file it cannot
            // fetch; the name helps a stack trace instead.
            source.push_str(&format!(
                "\n//# sourceURL=chrome-extension://{}/{}",
                loaded.id, file
            ));
            let script = UserScript::new(&source, frames, cs.at_start, world, &allow, &block);
            scripts.push(script);
        }
        for file in &cs.css {
            let Some(path) = store::contained(&loaded.dir, file) else {
                warn!(extension = %loaded.id, file, "a content style sheet is outside the extension");
                continue;
            };
            let Ok(source) = std::fs::read_to_string(&path) else {
                warn!(extension = %loaded.id, file, "a content style sheet is missing");
                continue;
            };
            let sheet = UserStyleSheet::new(&source, frames, None, &allow, &block);
            sheets.push(sheet);
        }
        (scripts, sheets)
    }
}
