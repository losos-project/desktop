//! A release already on a disk here: a release disk's, the ISO's own, or one
//! fetched into the scratch partition.
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::stage::Staged;

/// A directory holding a release's `SHA256SUMS`, its signature and the files
/// it lists.
#[derive(Debug, Clone, Copy)]
pub struct Held<'a> {
    pub dir: &'a Path,
}

impl Held<'_> {
    /// Every regular file there, whole, by the name sysupdate asks for.
    /// Links are left out: what they name need not be on this disk.
    ///
    /// # Errors
    /// When the directory cannot be read.
    pub fn files(&self) -> Result<BTreeMap<String, Staged>, String> {
        self.read()
            .map_err(|e| format!("{}: {e}", self.dir.display()))
    }

    fn read(&self) -> io::Result<BTreeMap<String, Staged>> {
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(self.dir)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if let (true, Ok(name)) = (meta.is_file(), entry.file_name().into_string()) {
                let staged = Staged {
                    paths: vec![entry.path()],
                    size: meta.len(),
                };
                files.insert(name, staged);
            }
        }
        Ok(files)
    }
}
