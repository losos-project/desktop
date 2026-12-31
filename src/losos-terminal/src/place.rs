//! Where things are, on the computer and in the container.

use std::path::{Path, PathBuf};

use crate::person::Person;

/// In the container.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// The commands that run outside. `NixOS` has this folder first on
    /// `PATH`, also where a shell sets that anew.
    Commands,
    /// The socket they go through.
    Door,
    /// Files that stand in for the computer's.
    Own,
    /// The desktop, for the windows of programs.
    Windows,
}

impl Place {
    pub const fn path(self) -> &'static str {
        match self {
            Self::Commands => "/run/wrappers/bin",
            Self::Door => "/run/losos-terminal/door",
            Self::Own => "/run/losos-terminal/own",
            Self::Windows => "/run/losos-terminal/windows",
        }
    }
}

/// On the computer, in the person's runtime folder.
#[derive(Clone, Debug)]
pub struct Folder(PathBuf);

impl Folder {
    pub fn of(person: &Person) -> Self {
        Self(person.runtime().join("losos-terminal"))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Where the container's `/` is put together.
    pub fn root(&self) -> PathBuf {
        self.0.join("root")
    }

    /// The files that stand in for the computer's in there.
    pub fn own(&self) -> PathBuf {
        self.0.join("own")
    }

    /// Where commands come out of the container.
    pub fn door(&self) -> PathBuf {
        self.0.join("door")
    }

    /// Where the container's first program waits for its network.
    pub fn start(&self) -> PathBuf {
        self.0.join("start")
    }

    /// Where a window asks to come in.
    pub fn visitors(&self) -> PathBuf {
        self.0.join("visitors")
    }

    /// The desktop, for the windows of programs in the container.
    pub fn windows(&self) -> PathBuf {
        self.0.join("windows")
    }
}
