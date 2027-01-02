//! The lists of PCI functions the passthrough unit reads.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

/// One of them, one address a line.
#[derive(Debug)]
pub struct List<'a> {
    functions: &'a BTreeSet<String>,
}

impl<'a> List<'a> {
    #[must_use]
    pub fn new(functions: &'a BTreeSet<String>) -> Self {
        Self { functions }
    }

    /// Writes it to `path`, whose directory it makes.
    ///
    /// # Errors
    /// When either cannot be written.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text: String = self
            .functions
            .iter()
            .flat_map(|function| [function, "\n"])
            .collect();
        fs::write(path, text)
    }
}
