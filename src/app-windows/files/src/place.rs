//! Where a file is: a path as SFTP writes it, and as the system does.

use std::path::{Path, PathBuf};

use crate::status::Status;

#[cfg_attr(windows, path = "place/windows.rs")]
#[cfg_attr(not(windows), path = "place/unix.rs")]
mod system;

/// What systems do differently with paths.
trait Paths {
    /// The person's home, as SFTP writes it.
    fn home() -> Vec<u8>;
    fn place(parts: &[&[u8]]) -> Result<Place, Status>;
    fn text(path: &Path) -> Vec<u8>;
    fn drives() -> Vec<PathBuf>;
    fn link(target: &[u8], at: &Path) -> Result<(), Status>;
}

/// A place in the system's files, always from the top. An empty path is
/// above the drives, in a system that has no single top folder.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Place(PathBuf);

impl Place {
    /// The place `text` names. One that does not start at the top is in the
    /// person's home.
    pub fn of(text: &[u8]) -> Result<Self, Status> {
        if text.contains(&0) {
            return Err(Status::BadMessage);
        }
        let mut parts: Vec<&[u8]> = Vec::new();
        let home = system::Here::home();
        if !text.starts_with(b"/") {
            parts.extend(home.split(|byte| *byte == b'/'));
        }
        parts.extend(text.split(|byte| *byte == b'/'));
        let mut kept: Vec<&[u8]> = Vec::new();
        for part in parts {
            match part {
                b"" | b"." => {}
                b".." => {
                    kept.pop();
                }
                name => kept.push(name),
            }
        }
        system::Here::place(&kept)
    }

    pub fn is_top(&self) -> bool {
        self.0.as_os_str().is_empty()
    }

    /// The folder or file, if this is one and not the top above them.
    pub fn path(&self) -> Result<&Path, Status> {
        if self.is_top() {
            return Err(Status::Denied);
        }
        Ok(&self.0)
    }

    /// As SFTP writes it.
    pub fn text(&self) -> Vec<u8> {
        if self.is_top() {
            return b"/".to_vec();
        }
        system::Here::text(&self.0)
    }

    /// The drives, where the top is above them.
    pub fn drives() -> Vec<PathBuf> {
        system::Here::drives()
    }

    /// Text such as a link's target, as SFTP writes it.
    pub fn link_text(target: &Path) -> Vec<u8> {
        system::Here::text(target)
    }

    /// # Errors
    /// If the system has no such links, or cannot make this one.
    pub fn link(target: &[u8], at: &Path) -> Result<(), Status> {
        system::Here::link(target, at)
    }
}

#[cfg(test)]
mod tests;
