//! Which of the listed windows the host should see.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use app_windows_protocol::{WindowInfo, WindowKind};

use super::list::Listed;
use crate::apps::Apps;
use crate::filter::Server;

/// Reads the window list for what the host should see.
pub struct Scanner {
    own: Server,
    apps: Arc<Apps>,
    /// Programs by process, which stay the same as long as the process does.
    programs: HashMap<u32, Option<String>>,
}

impl Scanner {
    pub fn new(apps: Arc<Apps>) -> Self {
        Scanner {
            own: Server {
                pid: std::process::id(),
                console: windows_console::window(),
            },
            apps,
            programs: HashMap::new(),
        }
    }

    /// The windows to show, with the process each belongs to.
    pub fn scan(&mut self, listed: &[Listed]) -> BTreeMap<u32, (WindowInfo, u32)> {
        let mut current = BTreeMap::new();
        for (i, w) in listed.iter().enumerate() {
            if let Some(info) = self.one(listed, i) {
                current.insert(info.window, (info, w.pid));
            }
        }
        self.programs
            .retain(|pid, _| listed.iter().any(|w| w.pid == *pid));
        current
    }

    fn one(&mut self, listed: &[Listed], i: usize) -> Option<WindowInfo> {
        let w = &listed[i];
        if w.hidden_from(self.own) {
            return None;
        }
        let program = self
            .programs
            .entry(w.pid)
            .or_insert_with(|| Apps::process_of(w.id))
            .clone();
        if program.as_deref().is_some_and(Listed::is_furniture_program) {
            return None;
        }
        let (kind, parent) = if w.is_popup() {
            // Over the window of its app behind it.
            let behind = listed[i + 1..].iter().find(|o| {
                o.pid == w.pid && !o.is_popup() && o.is_normal_candidate() && o.big_enough()
            })?;
            (WindowKind::Popup, Some(behind.id))
        } else {
            if !w.is_normal_candidate() || !w.big_enough() {
                return None;
            }
            let desktop = listed.iter().find(|o| o.is_desktop());
            let kind = if desktop.is_some_and(|desktop| w.fills(desktop)) {
                WindowKind::Fullscreen
            } else {
                WindowKind::Normal
            };
            (kind, None)
        };
        Some(WindowInfo {
            window: w.id,
            app: self.apps.app_of(w.id, &w.title)?,
            title: w.title.clone(),
            x: f64::from(w.x),
            y: f64::from(w.y),
            width: f64::from(w.width),
            height: f64::from(w.height),
            scale: 1.0,
            kind,
            parent,
        })
    }
}
