//! Whether focus mode is on (docs/focus-mode.md): a game or a fullscreen
//! window has the person's attention, and the memory is better with it.

use std::path::{Path, PathBuf};

/// The files `losos-focus` keeps, one for each that has focus on.
#[derive(Debug)]
pub struct Focus(PathBuf);

impl Focus {
    /// That of the person whose session this is.
    pub fn here() -> Self {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
        Self(Path::new(&runtime).join("losos-focus/held"))
    }

    pub fn is_on(&self) -> bool {
        let held = std::fs::read_dir(&self.0);
        held.is_ok_and(|mut held| held.next().is_some())
    }
}

#[cfg(test)]
mod tests;
