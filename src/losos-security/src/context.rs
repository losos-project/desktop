//! Where the checks look: the running system, or a fixture tree in its place.

use std::fs;
use std::path::PathBuf;

pub struct Context {
    root: PathBuf,
}

impl Context {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Resolve an absolute system path against this context's root.
    #[must_use]
    pub fn path(&self, absolute: &str) -> PathBuf {
        self.root.join(absolute.trim_start_matches('/'))
    }

    #[must_use]
    pub fn read(&self, absolute: &str) -> Option<String> {
        fs::read_to_string(self.path(absolute))
            .ok()
            .map(|text| text.trim().to_string())
    }

    #[must_use]
    pub fn exists(&self, absolute: &str) -> bool {
        self.path(absolute).exists()
    }

    /// Entries of a directory, sorted, or none when it does not exist. The
    /// directory is read and sorted before this returns, so the order is
    /// fixed however the caller walks it.
    pub fn entries(&self, absolute: &str) -> impl Iterator<Item = String> {
        let mut found: Vec<String> = fs::read_dir(self.path(absolute))
            .map(|dir| {
                dir.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        found.into_iter()
    }
}
