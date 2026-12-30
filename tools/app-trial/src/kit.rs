//! What is built with Nix: both Flatpaks, and a desktop to open windows on.

use std::path::{Path, PathBuf};

/// The folder kit.nix makes.
#[derive(Clone, Debug)]
pub struct Kit(PathBuf);

impl Kit {
    pub fn at(folder: &Path) -> std::io::Result<Self> {
        folder.canonicalize().map(Self)
    }

    pub fn path(&self, part: &str) -> PathBuf {
        self.0.join(part)
    }

    pub fn program(&self, name: &str) -> PathBuf {
        self.0.join("bin").join(name)
    }
}
