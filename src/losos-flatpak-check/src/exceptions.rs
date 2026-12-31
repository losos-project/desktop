//! The exceptions for single apps (nixos/flatpak-exceptions).

use std::{
    fs,
    path::{Path, PathBuf},
};

use miette::{Result, miette};

/// The folder of exceptions: `<remote>/<app ID>`.
pub struct Exceptions(PathBuf);

impl Exceptions {
    /// The ones in a folder, which has to be there.
    pub fn new(folder: &Path) -> Result<Self> {
        if folder.is_dir() {
            Ok(Self(folder.to_owned()))
        } else {
            Err(miette!("{} is no folder", folder.display()))
        }
    }

    /// Whether an app, `app/<ID>/x86_64/<branch>`, runs without the
    /// preloaded allocator.
    pub fn leave_out(&self, remote: &str, app: &str) -> bool {
        let Some(id) = app.split('/').nth(1) else {
            return false;
        };
        fs::read_to_string(self.0.join(remote).join(id)).is_ok_and(|text| {
            text.lines()
                .filter_map(|line| line.strip_prefix("unset-environment="))
                .any(|names| names.split(';').any(|name| name == "LD_PRELOAD"))
        })
    }
}

#[cfg(test)]
mod tests;
