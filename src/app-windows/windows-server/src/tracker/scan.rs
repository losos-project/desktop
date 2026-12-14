//! Which of the listed windows the host should see.

use std::collections::{BTreeMap, HashMap};

use app_windows_protocol::{WindowInfo, WindowKind};

use super::list::Listed;
use super::Geometry;
use crate::apps;

/// Reads the window list for what the host should see.
pub struct Scanner {
    own: u32,
    /// Programs by process, which stay the same as long as the process does.
    programs: HashMap<u32, Option<String>>,
}

impl Scanner {
    pub fn new() -> Self {
        Scanner {
            own: std::process::id(),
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
        if w.pid == self.own || w.is_furniture() {
            return None;
        }
        let program = self
            .programs
            .entry(w.pid)
            .or_insert_with(|| apps::exe_of(w.pid).map(|p| p.to_lowercase()))
            .clone();
        if program.as_deref().is_some_and(Listed::is_furniture_program) {
            return None;
        }
        let (width, height) = w.size();
        if width < 1.0 || height < 1.0 {
            return None;
        }
        let (kind, parent) = if w.is_popup() {
            // Over the window of its app behind it.
            let behind = listed[i + 1..].iter().find(|o| {
                o.pid == w.pid && !o.is_popup() && o.is_normal_candidate() && o.big_enough()
            })?;
            (WindowKind::Popup, Some(Geometry::id_of(behind.window)))
        } else {
            if !w.is_normal_candidate() || !w.big_enough() {
                return None;
            }
            (WindowKind::Normal, None)
        };
        let scale = w.scale();
        Some(WindowInfo {
            window: Geometry::id_of(w.window),
            app: apps::app_of(w.window, w.pid)?,
            title: w.title.clone(),
            x: f64::from(w.frame.left) / scale,
            y: f64::from(w.frame.top) / scale,
            width,
            height,
            scale,
            kind,
            parent,
        })
    }
}
