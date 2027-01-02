//! Who has focus on: GameMode, a window that fills the screen, or a person
//! by hand. Work waits until the last of them has let go.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

/// What turned focus on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Holder {
    /// `losos-focus start` in a terminal.
    Hand,
    /// A program that asked GameMode, as games do.
    GameMode,
    /// A window that fills the screen, whichever app's it is.
    Fullscreen,
}

impl Holder {
    /// The holder `--by` names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::all().into_iter().find(|holder| holder.key() == name)
    }

    fn all() -> [Self; 3] {
        [Self::Hand, Self::GameMode, Self::Fullscreen]
    }

    /// Its name for `--by`, and that of its file.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::GameMode => "gamemode",
            Self::Fullscreen => "fullscreen",
        }
    }

    /// The template of the system unit that pauses the system's work for it.
    /// That for a fullscreen window leaves the language model running.
    #[must_use]
    pub fn template(self) -> &'static str {
        match self {
            Self::Hand | Self::GameMode => "losos-focus",
            Self::Fullscreen => "losos-fullscreen",
        }
    }
}

/// Keeps every other `losos-focus` with the same directory waiting until it is
/// dropped.
#[derive(Debug)]
pub struct Turn {
    _locked: File,
}

impl Turn {
    /// Waits for the one before.
    ///
    /// # Errors
    ///
    /// When `directory` cannot be written.
    pub fn take(directory: &Path) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        let turn = File::create(directory.join("turn"))?;
        turn.lock()?;
        Ok(Self { _locked: turn })
    }
}

/// The holders of one person's focus, a file each in their runtime
/// directory. Only one `losos-focus` at a time has them open.
#[derive(Debug)]
pub struct Holders {
    held: PathBuf,
    _turn: Turn,
}

impl Holders {
    /// Waits for another `losos-focus` to be done with them.
    ///
    /// # Errors
    ///
    /// When `directory` cannot be written.
    pub fn open(directory: &Path) -> io::Result<Self> {
        let held = directory.join("held");
        fs::create_dir_all(&held)?;
        let turn = Turn::take(directory)?;
        Ok(Self { held, _turn: turn })
    }

    /// # Errors
    ///
    /// When its file cannot be written.
    pub fn add(&self, holder: Holder) -> io::Result<()> {
        fs::write(self.held.join(holder.key()), "")
    }

    /// # Errors
    ///
    /// When its file cannot be removed.
    pub fn remove(&self, holder: Holder) -> io::Result<()> {
        match fs::remove_file(self.held.join(holder.key())) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Those that have focus on.
    #[must_use]
    pub fn now(&self) -> Vec<Holder> {
        let mut holders = Holder::all().to_vec();
        holders.retain(|holder| self.held.join(holder.key()).exists());
        holders
    }
}

#[cfg(test)]
mod tests;
