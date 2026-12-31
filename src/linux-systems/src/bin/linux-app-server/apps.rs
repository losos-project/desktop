//! The apps there are.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use app_windows_protocol::AppInfo;
use base64::{Engine as _, engine::general_purpose::STANDARD};

use crate::{entry::Entry, icon::Icons, os::Os};

/// Every app a person could open, by id.
pub struct Apps(BTreeMap<String, Entry>);

impl Apps {
    pub fn installed() -> Self {
        Self::within(&Os::data_folders(), Os::has_program)
    }

    /// The apps below `folders`. The first that names an app says what it
    /// is, or that it is hidden, as for any desktop.
    fn within(folders: &[PathBuf], is_there: fn(&str) -> bool) -> Self {
        let mut apps = BTreeMap::new();
        for folder in folders.iter().map(|folder| folder.join("applications")) {
            for path in Self::entries(&folder) {
                let Some(id) = Entry::id(&folder, &path) else {
                    continue;
                };
                apps.entry(id).or_insert_with(|| {
                    let text = fs::read_to_string(&path).ok()?;
                    Entry::parse(&text, is_there)
                });
            }
        }
        Self(
            apps.into_iter()
                .filter_map(|(id, entry)| Some((id, entry?)))
                .collect(),
        )
    }

    /// The desktop entries in `folder` and the folders in it.
    fn entries(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut left = vec![folder.to_owned()];
        while let Some(folder) = left.pop() {
            for file in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = file.path();
                // A link is only ever followed to a file.
                if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                    left.push(path);
                } else if path.extension().is_some_and(|end| end == "desktop") {
                    found.push(path);
                }
            }
        }
        found
    }

    pub fn listed(&self) -> Vec<AppInfo> {
        let icons = Icons::here();
        let listed = |(id, entry): (&String, &Entry)| AppInfo {
            id: id.clone(),
            name: entry.name().to_owned(),
            icon: entry
                .icon()
                .and_then(|name| icons.png(name))
                .map(|png| STANDARD.encode(png)),
            opens: entry.opens().to_vec(),
        };
        self.0.iter().map(listed).collect()
    }

    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.0.get(id)
    }
}

#[cfg(test)]
mod tests;
