//! Where a guest's setup keeps its files, all in the person's home.

use std::{
    fs, io,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::guest::Guest;

/// A guest's folders.
pub struct Places {
    command: &'static str,
    /// What its apps' entries and its token's folder start with.
    prefix: &'static str,
    state: PathBuf,
    data: PathBuf,
    config: PathBuf,
    runtime: PathBuf,
}

impl Places {
    pub fn of(guest: Guest) -> Self {
        Self {
            prefix: guest.prefix(),
            ..Self::named(guest.command())
        }
    }

    /// The folders of the program `command`.
    pub fn named(command: &'static str) -> Self {
        let base = |variable: &str, fallback: &str| {
            std::env::var_os(variable)
                .filter(|value| !value.is_empty())
                .map_or_else(
                    || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback),
                    PathBuf::from,
                )
        };
        Self {
            command,
            prefix: command,
            state: base("XDG_STATE_HOME", ".local/state").join(command),
            data: base("XDG_DATA_HOME", ".local/share"),
            config: base("XDG_CONFIG_HOME", ".config"),
            runtime: base("XDG_RUNTIME_DIR", ".cache"),
        }
    }

    /// The secret the guest's app server knows this person by.
    pub fn token(&self) -> Option<String> {
        let folder = self.config.join("app-windows").join(self.prefix);
        fs::read_to_string(folder.join("token")).ok()
    }

    /// Why the setup gave up, when it did.
    pub fn problem(&self) -> Option<String> {
        let text = fs::read_to_string(self.state.join("problem")).ok()?;
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// Notes that a first setup is under way, until `end` or until the
    /// setup's unit ends by itself, whether it is through or gives up
    /// (windows-apps.nix).
    pub fn begin(&self) -> io::Result<()> {
        fs::create_dir_all(&self.state)?;
        fs::write(self.state.join("unfinished"), "")
    }

    /// Forgets a setup that `begin` noted.
    pub fn end(&self) {
        // Most of the time there is none.
        let _ = fs::remove_file(self.state.join("unfinished"));
    }

    /// Leaves why the setup gives up.
    pub fn give_up(&self, why: &str) {
        // A disk that is full to the last byte takes no note either.
        let _ = fs::write(self.state.join("problem"), format!("{why}\n"));
    }

    /// How long the guest has shown its stop sign, counted from the first
    /// time this was asked while it did.
    pub fn sign_age(&self) -> Duration {
        let note = self.state.join("stop-sign");
        let since = fs::metadata(&note).and_then(|note| note.modified());
        let Ok(since) = since else {
            // Without room for the note, the sign stays new.
            let _ = fs::write(note, "");
            return Duration::ZERO;
        };
        since.elapsed().unwrap_or_default()
    }

    /// Forgets a stop sign that is gone.
    pub fn sign_gone(&self) {
        // Most of the time there was none.
        let _ = fs::remove_file(self.state.join("stop-sign"));
    }

    /// Whether the person's answer `name` is kept there.
    pub fn noted(&self, name: &str) -> bool {
        self.state.join(name).exists()
    }

    /// Keeps the person's answer `name`, if it is one.
    pub fn note(&self, name: Option<&str>) -> io::Result<()> {
        fs::create_dir_all(&self.state)?;
        name.map_or(Ok(()), |name| fs::write(self.state.join(name), ""))
    }

    /// Drops the person's answer `name`, if there is one.
    pub fn forget(&self, name: Option<&str>) -> io::Result<()> {
        name.map_or(Ok(()), |name| fs::remove_file(self.state.join(name)))
    }

    /// Which card has the question, while it is shown.
    pub fn card(&self) -> Result<PathBuf, String> {
        let folder = self.runtime.join(self.command);
        fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        Ok(folder.join("card"))
    }

    /// Its own folder for what is large, such as a disk.
    pub fn data(&self) -> PathBuf {
        self.data.join(self.command)
    }

    /// How much of the container's image has been downloaded, while it is:
    /// Podman keeps the layers in this folder until it has them all.
    pub fn pulled(&self) -> Option<u64> {
        let pull = self.state.join("pull");
        pull.is_dir().then(|| Self::bytes_under(&pull))
    }

    /// What the guest's disk takes up here, its files `data.img` or
    /// `data.qcow2`, which start empty and grow as the guest writes. dockur
    /// keeps macOS's in a folder named after its version.
    pub fn disk(&self) -> u64 {
        Self::files(&self.data())
            .flat_map(|(path, metadata)| {
                let inside = Self::files(&path);
                std::iter::once((path, metadata)).chain(inside)
            })
            .filter(|(path, _)| path.file_stem().is_some_and(|stem| stem == "data"))
            .map(|(_, metadata)| metadata.blocks() * 512)
            .sum()
    }

    /// Whether the guest has listed its apps here before, which it does
    /// once its setup is through.
    pub fn has_apps(&self) -> bool {
        let start = format!("{}.", self.prefix);
        Self::files(&self.data.join("applications")).any(|(path, _)| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&start))
        })
    }

    fn files(folder: &Path) -> impl Iterator<Item = (PathBuf, fs::Metadata)> + use<> {
        fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
    }

    fn bytes_under(folder: &Path) -> u64 {
        Self::files(folder)
            .map(|(path, metadata)| {
                if metadata.is_dir() {
                    Self::bytes_under(&path)
                } else {
                    metadata.len()
                }
            })
            .sum()
    }
}

#[cfg(test)]
mod tests;
