//! Telling whether a file was changed, without reading it.

use std::{fs, path::Path, time::SystemTime};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stamp {
    size: u64,
    changed: Option<SystemTime>,
}

impl Stamp {
    /// None if there is no such file now.
    pub fn of(path: &Path) -> Option<Self> {
        let about = fs::metadata(path).ok()?;
        Some(Self {
            size: about.len(),
            changed: about.modified().ok(),
        })
    }

    pub const fn size(self) -> u64 {
        self.size
    }
}
