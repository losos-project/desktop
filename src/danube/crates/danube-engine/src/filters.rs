//! The content blockers losos-adblock compiles, loaded into every tab.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;

use tracing::{info, warn};

use super::emit;
use danube_shared::{Event, TabId};
use danube_webkit::{self, FilterStore, UserContentManager};

/// The rule sets in force, kept apart from the engine because the store's
/// callbacks run on their own schedule.
pub(super) struct Filters {
    /// Every open tab's content manager.
    pub(super) managers: HashMap<TabId, UserContentManager>,
    /// The rule sets loaded so far, for a tab that opens later.
    pub(super) loaded_sets: Vec<danube_webkit::Filter>,
    pub(super) store: FilterStore,
    pub(super) dir: PathBuf,
    /// The index's modification time when it was last read.
    pub(super) stamp: Option<SystemTime>,
    /// Identifiers of the sets now loaded, `<id>-<mtime>`, so a changed set
    /// compiles again under a new name and the old one can be removed.
    pub(super) current: Vec<String>,
}

impl Filters {
    /// Gives a new tab's content manager the rule sets loaded so far, and
    /// the ones to come.
    pub(super) fn attach(&mut self, tab: TabId, content: &UserContentManager) {
        for filter in &self.loaded_sets {
            content.add_filter(filter);
        }
        self.managers.insert(tab, content.clone());
    }
}

/// Reloads every rule set if losos-adblock compiled since the last look.
pub(super) fn reload_filters(filters: &Rc<RefCell<Filters>>) {
    let jobs = {
        let mut f = filters.borrow_mut();
        let index = f.dir.join("index");
        let stamp = std::fs::metadata(&index).and_then(|m| m.modified()).ok();
        if stamp == f.stamp {
            return;
        }
        f.stamp = stamp;
        let text = std::fs::read_to_string(&index).unwrap_or_default();
        let mut jobs = Vec::new();
        for id in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if id.contains(['/', '.']) {
                continue;
            }
            let path = f.dir.join(format!("{id}.json"));
            let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
                continue;
            };
            let secs = modified
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            jobs.push((format!("{id}-{secs}"), path));
        }
        for content in f.managers.values() {
            content.remove_all_filters();
        }
        f.loaded_sets.clear();
        f.current = jobs.iter().map(|(ident, _)| ident.clone()).collect();
        emit(Event::Filters(0));
        jobs
    };
    info!(sets = jobs.len(), "loading content blockers");
    let store = filters.borrow().store.clone();
    for (ident, path) in jobs {
        // A set compiled before is loaded as it is; one that is new or
        // changed is compiled from losos-adblock's JSON, which takes WebKit
        // a few seconds for a big list.
        let (filters, store2) = (filters.clone(), store.clone());
        store.load(&ident.clone(), move |loaded| {
            if let Ok(filter) = loaded {
                add_filter(&filters, &filter);
            } else {
                let (filters, set) = (filters.clone(), path.clone());
                store2.save_from_file(&ident, &set, move |saved| match saved {
                    Ok(filter) => add_filter(&filters, &filter),
                    Err(error) => {
                        warn!(set = %path.display(), error, "WebKit refused a rule set");
                    }
                });
            }
        });
    }
    // Removes the compiled sets no longer named, so the cache does not
    // grow with every daily compile.
    let (filters, store2) = (filters.clone(), store.clone());
    store.fetch_identifiers(move |identifiers| {
        let current = filters.borrow().current.clone();
        for ident in identifiers {
            if !current.contains(&ident) {
                store2.remove(&ident);
            }
        }
    });
}

fn add_filter(filters: &Rc<RefCell<Filters>>, filter: &danube_webkit::Filter) {
    let mut f = filters.borrow_mut();
    for content in f.managers.values() {
        content.add_filter(filter);
    }
    f.loaded_sets.push(filter.clone());
    emit(Event::Filters(f.loaded_sets.len()));
}
