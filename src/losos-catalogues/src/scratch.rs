//! A folder for the moment, for files another program has to read.

use std::{fs, path::PathBuf};

use crate::error::Error;

/// Gone, with what is in it, when this is dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    /// `name` keeps the sources apart, which are fetched at the same time.
    pub fn new(name: &str) -> Result<Self, Error> {
        let folder = std::env::temp_dir().join(format!("losos-{name}-{}", std::process::id()));
        // It fails if someone else made one with that name.
        fs::create_dir(&folder).map_err(|e| Error::File(folder.clone(), e))?;
        Ok(Self(folder))
    }

    /// The path of a file in it, as another program's argument.
    pub fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> Result<String, Error> {
        let path = self.path(name);
        fs::write(&path, bytes).map_err(|e| Error::File(PathBuf::from(&path), e))?;
        Ok(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
