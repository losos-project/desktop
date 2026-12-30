//! Where a system keeps its files, all in the person's home.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::system::System;

/// A system's folders.
pub struct Places {
    state: PathBuf,
    data: PathBuf,
    runtime: PathBuf,
}

impl Places {
    pub fn of(system: System) -> Self {
        let base = |variable: &str, fallback: &str| {
            std::env::var_os(variable)
                .filter(|value| !value.is_empty())
                .map_or_else(
                    || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback),
                    PathBuf::from,
                )
                .join(system.command())
        };
        Self {
            state: base("XDG_STATE_HOME", ".local/state"),
            data: base("XDG_DATA_HOME", ".local/share"),
            runtime: base("XDG_RUNTIME_DIR", ".cache"),
        }
    }

    #[cfg(test)]
    pub fn under(folder: &Path) -> Self {
        Self {
            state: folder.join("state"),
            data: folder.join("data"),
            runtime: folder.join("runtime"),
        }
    }

    /// Makes the folders, for nobody else to look into.
    pub fn make(&self) -> io::Result<()> {
        use std::os::unix::fs::DirBuilderExt as _;
        [&self.state, &self.data, &self.runtime]
            .into_iter()
            .try_for_each(|folder| {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(folder)
            })
    }

    pub fn data(&self) -> &Path {
        &self.data
    }

    /// What was downloaded, until it is unpacked.
    pub fn firmware(&self) -> PathBuf {
        self.data.join("firmware")
    }

    /// The system's `/`.
    pub fn root(&self) -> PathBuf {
        self.data.join("root")
    }

    /// Whether the system is unpacked: `fwprep install` writes this last.
    pub fn is_set_up(&self) -> bool {
        self.root().join("private/var/.data-volume").exists()
    }

    /// The setup's step and how far it is, as `fwprep` says it.
    pub fn progress(&self) -> PathBuf {
        self.state.join("progress")
    }

    /// The person's yes to running it here.
    pub fn accepted(&self) -> PathBuf {
        self.state.join("not-apple-hardware-accepted")
    }

    /// Where the running system serves its screen.
    pub fn screen(&self) -> PathBuf {
        self.runtime.join("screen")
    }

    /// Where `name` of the running system is served.
    pub fn socket(&self, name: &str) -> PathBuf {
        self.runtime.join(name)
    }

    /// Why the setup gave up, when it did.
    pub fn problem(&self) -> Option<String> {
        let text = fs::read_to_string(self.state.join("problem")).ok()?;
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// Leaves why the setup gives up, or with nothing forgets it.
    pub fn give_up(&self, why: &str) {
        // A disk that is full to the last byte takes no note either.
        let _ = fs::write(self.state.join("problem"), why);
    }

    /// Bytes downloaded so far.
    pub fn downloaded(&self) -> u64 {
        fs::read_dir(self.firmware())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.metadata().ok())
            .map(|file| file.len())
            .sum()
    }
}
