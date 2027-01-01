//! What the person, or who looks after the computer, changed of an app's
//! permissions.

use std::path::PathBuf;

use crate::names::AppId;
use crate::permissions::Permissions;
use crate::person::Person;

/// The folders Flatpak keeps the changes in. It prints an app's permissions
/// with them applied, where what was taken from an app looks like what the
/// app never asked for.
#[derive(Debug)]
pub struct Overrides([PathBuf; 3]);

impl Overrides {
    pub fn of(person: &Person) -> Self {
        Self([
            "/etc/flatpak/overrides".into(),
            "/var/lib/flatpak/overrides".into(),
            person.installation().join("overrides"),
        ])
    }

    /// The files about `app` and about every app, each read as what it
    /// gives. What it takes has a `!` in front there, or is `none`.
    pub fn about(&self, app: &AppId) -> Vec<Permissions> {
        let files = self.0.iter();
        let files = files.flat_map(|folder| ["global", app.as_str()].map(|f| folder.join(f)));
        files
            .filter_map(|file| std::fs::read_to_string(file).ok())
            .map(|text| Permissions::new(text, vec![]))
            .collect()
    }

    /// What LosOS changes for `app` from `remote`, if anything.
    pub fn exception(remote: &str, app: &AppId) -> Option<Permissions> {
        let folder = PathBuf::from("/etc/flatpak/overrides").join(remote);
        let text = std::fs::read_to_string(folder.join(app.as_str())).ok()?;
        Some(Permissions::new(text, vec![]))
    }
}

#[cfg(test)]
mod tests;
