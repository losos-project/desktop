//! The media types of the files a guest's app opens. Windows and macOS know
//! kinds of files by the endings of their names, and desktops here by type.

use std::collections::HashMap;
use std::path::PathBuf;

/// The type of each ending, by shared-mime-info's list.
#[derive(Clone, Debug, Default)]
pub struct Types(HashMap<String, String>);

impl Types {
    /// What this computer knows.
    #[must_use]
    pub fn here() -> Self {
        let shared = std::env::var_os("XDG_DATA_DIRS").filter(|d| !d.is_empty());
        let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let lists: Vec<PathBuf> = std::env::split_paths(&shared)
            .map(|folder| folder.join("mime/globs2"))
            .collect();
        let mut own = Self::default();
        for list in lists {
            own.add(&std::fs::read_to_string(list).unwrap_or_default());
        }
        own
    }

    /// The first line that names an ending has the most weight.
    pub(crate) fn add(&mut self, list: &str) {
        for line in list.lines() {
            let mut fields = line.split(':').skip(1);
            let (Some(kind), Some(pattern)) = (fields.next(), fields.next()) else {
                continue;
            };
            if let Some(ending) = pattern.strip_prefix('*') {
                self.0
                    .entry(ending.to_lowercase())
                    .or_insert_with(|| kind.to_owned());
            }
        }
    }

    /// The types among `opens`, and those of the endings among them.
    #[must_use]
    pub fn of(&self, opens: &[String]) -> Vec<String> {
        let plain = |c: char| c.is_ascii_alphanumeric() || "/+-._".contains(c);
        let mut found = Vec::new();
        for one in opens {
            let kind = if one.starts_with('.') {
                self.0.get(&one.to_lowercase())
            } else {
                // Without a sign that would end the entry's line or list.
                Some(one).filter(|one| one.contains('/') && one.chars().all(plain))
            };
            if let Some(kind) = kind.filter(|kind| !found.contains(kind)) {
                found.push(kind);
            }
        }
        found.into_iter().cloned().collect()
    }
}
