//! A Flatpak app: its ID, where it is installed, and what it is called.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

use crate::keyfile::KeyFile;

/// An app's ID, such as `org.example.App`, which is safe as a file's name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppId(String);

impl AppId {
    #[must_use]
    pub fn new(name: &OsStr) -> Option<Self> {
        let name = name.to_str()?;
        let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
        (name.contains('.')
            && !name.starts_with('.')
            && name.len() < 256
            && name.chars().all(plain))
        .then(|| Self(name.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where Flatpak keeps the person's apps and the computer's.
#[derive(Clone, Debug)]
pub struct Installations {
    person: PathBuf,
    computer: PathBuf,
}

impl Installations {
    #[must_use]
    pub fn new(person: PathBuf, computer: PathBuf) -> Self {
        Self { person, computer }
    }

    /// The ones Flatpak itself would use, for the person with `home`.
    #[must_use]
    pub fn of_home(home: &Path) -> Self {
        let folder = |name: &str, otherwise: PathBuf| {
            std::env::var_os(name).map_or(otherwise, PathBuf::from)
        };
        let data = folder("XDG_DATA_HOME", home.join(".local/share"));
        Self::new(
            folder("FLATPAK_USER_DIR", data.join("flatpak")),
            folder("FLATPAK_SYSTEM_DIR", "/var/lib/flatpak".into()),
        )
    }

    /// The app's metadata, from the installation Flatpak would run it from.
    #[must_use]
    pub fn metadata(&self, app: &AppId) -> Option<KeyFile> {
        let path = self.deployed(app)?.join("metadata");
        Some(KeyFile::read(&path))
    }

    /// The changes to permissions in the order they count, the last most:
    /// the computer's for every app and for `app`, then the person's.
    #[must_use]
    pub fn overrides(&self, app: &AppId) -> Vec<KeyFile> {
        [&self.computer, &self.person]
            .iter()
            .flat_map(|at| ["global", app.as_str()].map(|file| at.join("overrides").join(file)))
            .map(|path| KeyFile::read(&path))
            .collect()
    }

    /// What the app calls itself in its launcher, if that is fit to show.
    #[must_use]
    pub fn name(&self, app: &AppId) -> Option<String> {
        let launcher = format!("export/share/applications/{}.desktop", app.as_str());
        let name: String = KeyFile::read(&self.deployed(app)?.join(launcher))
            .get("Desktop Entry", "Name")?
            .chars()
            .filter(|c| c.is_alphanumeric() || " .-_&+'!:".contains(*c))
            .take(48)
            .collect();
        (!name.trim().is_empty()).then(|| name.trim().to_owned())
    }

    fn deployed(&self, app: &AppId) -> Option<PathBuf> {
        let current = |at: &Path| at.join("app").join(app.as_str()).join("current/active");
        [&self.person, &self.computer]
            .into_iter()
            .map(|at| current(at))
            .find(|deploy| deploy.join("metadata").is_file())
    }
}
