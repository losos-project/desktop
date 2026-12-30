//! The apps there are.

use std::{
    fs::{self, DirBuilder},
    io,
    os::unix::fs::DirBuilderExt as _,
    path::{Path, PathBuf},
};

use app_windows_protocol::AppInfo;

use crate::bundle::Bundle;

/// Every app a person could open from the Finder, by name.
pub struct Apps(Vec<Bundle>);

impl Apps {
    /// Where the system and people put them, before the person's own folder.
    const FOLDERS: [&str; 4] = [
        "/Applications",
        "/Applications/Utilities",
        "/System/Applications",
        "/System/Applications/Utilities",
    ];

    pub fn installed() -> Self {
        let folders = Self::FOLDERS.iter().map(PathBuf::from);
        Self::within(folders.chain([Self::home().join("Applications")]))
    }

    /// The apps in `folders`. Two copies of one app are one, the first.
    fn within(folders: impl Iterator<Item = PathBuf>) -> Self {
        let mut apps: Vec<Bundle> = Vec::new();
        for entry in folders.filter_map(|f| fs::read_dir(f).ok()).flatten() {
            let Some(app) = entry.ok().and_then(|entry| Bundle::read(&entry.path())) else {
                continue;
            };
            if !apps.iter().any(|other| other.id() == app.id()) {
                apps.push(app);
            }
        }
        apps.sort_by_key(|app| app.name().to_lowercase());
        Self(apps)
    }

    pub fn listed(&self) -> Vec<AppInfo> {
        self.0.iter().map(Bundle::info).collect()
    }

    pub fn find(&self, id: &str) -> Option<&Bundle> {
        self.0.iter().find(|app| app.id() == id)
    }

    /// A folder only the person can read, for the apps' Wayland sockets.
    pub fn runtime_folder() -> io::Result<PathBuf> {
        let folder = Self::home().join("Library/Caches/org.losos.apps");
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
        Ok(folder)
    }

    fn home() -> PathBuf {
        std::env::var_os("HOME").map_or_else(|| Path::new("/").to_owned(), PathBuf::from)
    }
}

#[cfg(test)]
mod tests;
