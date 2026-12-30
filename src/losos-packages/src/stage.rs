//! A copy of the package for the guest: only this one file, under a plain
//! name, and out of reach of the app that asked.

use std::{
    fs::{self, DirBuilder, File},
    io::{self, Seek as _},
    os::unix::fs::DirBuilderExt as _,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// The folder of the copies, one for each package under way.
#[derive(Debug)]
pub struct Stage {
    folder: PathBuf,
    made: AtomicU64,
}

/// A copy, which goes when this does.
#[derive(Debug)]
pub struct Copy {
    folder: PathBuf,
    file: PathBuf,
}

impl Stage {
    /// Empties it of what an earlier run left.
    pub fn new(folder: PathBuf) -> Self {
        // Most of the time there is none.
        let _ = fs::remove_dir_all(&folder);
        Self {
            folder,
            made: AtomicU64::new(0),
        }
    }

    /// # Errors
    /// If the file cannot be read, or does not fit on the disk.
    pub fn copy(&self, mut from: &File, name: &str) -> io::Result<Copy> {
        let number = self.made.fetch_add(1, Ordering::Relaxed);
        let folder = self.folder.join(number.to_string());
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
        let copy = Copy {
            file: folder.join(name),
            folder,
        };
        from.rewind()?;
        // On the home's btrfs this shares the blocks and takes no room.
        io::copy(&mut from, &mut File::create_new(&copy.file)?)?;
        Ok(copy)
    }
}

impl Copy {
    pub fn path(&self) -> &Path {
        &self.file
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        // The next start empties the whole folder.
        let _ = fs::remove_dir_all(&self.folder);
    }
}
