//! The menu bar of apps on Firefox's engine, for the desktop's top bar.

use std::path::{Path, PathBuf};

use crate::engine::Engine;
use crate::permissions::Permissions;

/// These apps hide their menu bar until Alt is pressed. They hand it to the
/// desktop instead if two settings say so and they find the library for it,
/// which Flathub's runtimes do not have. Both are in the folder that
/// [`crate::Inside`] puts where the app looks for the computer's settings,
/// so they hold from its first start on, and the person can change them.
#[derive(Debug, Eq, PartialEq)]
pub struct Menus {
    /// The folder of the app's files.
    files: PathBuf,
    /// What the app calls itself, and its settings' folder.
    name: String,
}

impl Menus {
    /// Those of the app that is installed in `location`.
    pub fn of(location: &Path) -> Option<Self> {
        let files = location.join("files");
        let Some(Engine::Firefox(folder)) = Engine::of(&files) else {
            return None;
        };
        let about = std::fs::read_to_string(folder.join("application.ini")).ok()?;
        let name = about.lines().find_map(|line| line.strip_prefix("Name="))?;
        let name = name.trim().to_ascii_lowercase();
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ');
        (!name.is_empty() && name.chars().all(fits)).then_some(Self { files, name })
    }

    /// Where the app looks for the settings, as the host has it.
    pub fn settings(&self) -> PathBuf {
        self.files.join("etc").join(&self.name)
    }

    /// The option of `flatpak run` that leads the app to the library, after
    /// what it has of its own.
    pub fn option(&self, permissions: &Permissions) -> String {
        let variable = "LD_LIBRARY_PATH";
        let theirs = permissions.values("Environment");
        let theirs = theirs.filter(|(name, folders)| *name == variable && !folders.is_empty());
        let ours = format!("/app/etc/{}/lib", self.name);
        let folders = theirs.map(|(_, folders)| folders.to_owned());
        let folders: Vec<_> = folders.chain([ours]).collect();
        format!("--env={variable}={}", folders.join(":"))
    }
}

#[cfg(test)]
mod tests;
