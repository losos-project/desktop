//! Where a person's things are.

use std::{
    env,
    path::{Path, PathBuf},
};

/// The person's folders, and the ones all programs share.
#[derive(Clone, Debug)]
pub struct Places {
    home: PathBuf,
    runtime: PathBuf,
    /// The person's own first, as for any desktop.
    data: Vec<PathBuf>,
    config: Vec<PathBuf>,
}

impl Places {
    /// The ones of whoever runs this.
    pub fn here() -> Self {
        let set = |name: &str| env::var_os(name).filter(|value| !value.is_empty());
        let home = PathBuf::from(set("HOME").unwrap_or_default());
        let folder = |name: &str, fallback: &str| {
            set(name).map_or_else(|| home.join(fallback), PathBuf::from)
        };
        let all = |own: PathBuf, name: &str, fallback: &str| {
            let shared = set(name).unwrap_or_else(|| fallback.into());
            let mut folders = vec![own];
            folders.extend(env::split_paths(&shared));
            folders
        };
        Self {
            runtime: folder("XDG_RUNTIME_DIR", ".cache"),
            data: all(
                folder("XDG_DATA_HOME", ".local/share"),
                "XDG_DATA_DIRS",
                "/usr/local/share:/usr/share",
            ),
            config: all(
                folder("XDG_CONFIG_HOME", ".config"),
                "XDG_CONFIG_DIRS",
                "/etc/xdg",
            ),
            home,
        }
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The person's own data, such as the systems they set up.
    pub fn own_data(&self) -> &Path {
        self.data.first().map_or(&self.home, PathBuf::as_path)
    }

    /// Where the desktop keeps the person's choices.
    pub fn own_config(&self) -> &Path {
        self.config.first().map_or(&self.home, PathBuf::as_path)
    }

    pub fn data(&self) -> &[PathBuf] {
        &self.data
    }

    pub fn config(&self) -> &[PathBuf] {
        &self.config
    }

    /// This program's folder, gone when the person signs out.
    pub fn router(&self) -> PathBuf {
        self.runtime.join("losos-router")
    }

    /// Below this each system's files are.
    pub fn systems(&self) -> PathBuf {
        self.router().join("files")
    }
}

#[cfg(test)]
mod tests;
