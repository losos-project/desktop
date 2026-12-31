//! Keeping a guest awake while its windows are open here.
//! `losos-guest-sleep` puts a system to sleep once nobody has had a shared
//! lock on its file for five minutes (docs/guest-sleep.md).

use std::{
    fs::{self, File},
    path::Path,
};

/// The lock of one guest.
pub struct Used {
    file: Option<File>,
    held: bool,
}

impl Used {
    /// `prefix` is what the guest's apps' ids start with, and its name to
    /// `losos-guest-sleep`.
    pub fn of(prefix: &str) -> Self {
        let file = std::env::var_os("XDG_RUNTIME_DIR").and_then(|runtime| {
            let folder = Path::new(&runtime).join("losos-guest-sleep");
            fs::create_dir_all(&folder).ok()?;
            let path = folder.join(format!("{prefix}.used"));
            File::options().create(true).append(true).open(path).ok()
        });
        Self { file, held: false }
    }

    /// Notes whether any window of the guest is open.
    pub fn while_open(&mut self, open: bool) {
        let Some(file) = self.file.as_ref().filter(|_| self.held != open) else {
            return;
        };
        let done = if open {
            file.lock_shared()
        } else {
            file.unlock()
        };
        self.held = done.is_ok() == open;
    }
}

#[cfg(test)]
mod tests;
