//! Where derisk publishes what Danube reads of the session.

use std::path::{Path, PathBuf};

/// derisk's folders in the session's runtime directory.
pub(crate) enum Folder {
    /// For apps in a sandbox: derisk answers them there with less, and it is
    /// all that Danube has as a Flatpak.
    Apps,
    /// For everything else in the session, and an older derisk's only one.
    Session,
}

impl Folder {
    fn name(&self) -> &'static str {
        match self {
            Self::Apps => "derisk-apps",
            Self::Session => "derisk",
        }
    }

    /// Where the file `name` can be under `runtime`, the best place first.
    pub(crate) fn places(runtime: &Path, name: &str) -> [PathBuf; 2] {
        [Self::Apps, Self::Session].map(|folder| runtime.join(folder.name()).join(name))
    }
}

#[cfg(test)]
mod tests;
