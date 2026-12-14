//! Files a host hands over, such as a disk image or an installer package
//! downloaded there: written into the person's Downloads folder as the
//! pieces come, and opened once whole, as a double click in the file manager
//! would open them.
//!
//! Plain file handling, so it is tested on any system; how a file is opened
//! is the guest's, handed in as [`Opener`].

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use app_windows_protocol::{FileData, FileSaved, FileStart};

/// What one connection is sending. Files it never finished are removed
/// when it goes, rather than left half written for someone to open.
pub struct Incoming {
    folder: PathBuf,
    opener: Opener,
    files: HashMap<u32, Receiving>,
}

/// Opens a file as the guest's file manager would: a disk image is mounted,
/// an installer starts.
pub type Opener = fn(&Path) -> Result<(), String>;

struct Receiving {
    out: BufWriter<File>,
    path: PathBuf,
    size: u64,
    written: u64,
    open: bool,
}

impl Incoming {
    pub fn new(folder: PathBuf, opener: Opener) -> Self {
        Incoming {
            folder,
            opener,
            files: HashMap::new(),
        }
    }

    /// Begins receiving a file under a free name in the folder.
    ///
    /// # Errors
    ///
    /// When the file cannot be created.
    pub fn start(&mut self, start: &FileStart) -> Result<(), String> {
        if self.files.contains_key(&start.file) {
            return Err(format!("file {} is already being sent", start.file));
        }
        fs::create_dir_all(&self.folder).map_err(|e| format!("{}: {e}", self.folder.display()))?;
        let name = file_name(&start.name)?;
        // A new name rather than over a file already there, as browsers do.
        let (path, file) = (1..1000)
            .find_map(|n| {
                let path = self.folder.join(numbered(&name, n));
                match OpenOptions::new().write(true).create_new(true).open(&path) {
                    Ok(file) => Some(Ok((path, file))),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(e) => Some(Err(format!("{}: {e}", path.display()))),
                }
            })
            .unwrap_or_else(|| Err(format!("{name}: too many files of that name")))?;
        self.files.insert(
            start.file,
            Receiving {
                out: BufWriter::with_capacity(1 << 20, file),
                path,
                size: start.size,
                written: 0,
                open: start.open,
            },
        );
        Ok(())
    }

    /// Writes a piece of the file.
    ///
    /// # Errors
    ///
    /// When there is no such file, it grows past its size or writing fails.
    pub fn data(&mut self, data: &FileData) -> Result<(), String> {
        let receiving = self
            .files
            .get_mut(&data.file)
            .ok_or_else(|| format!("no file {} is being sent", data.file))?;
        receiving.written += data.data.len() as u64;
        let result = if receiving.written > receiving.size {
            Err(format!(
                "{}: more than the {} bytes it was said to have",
                receiving.path.display(),
                receiving.size
            ))
        } else {
            receiving
                .out
                .write_all(&data.data)
                .map_err(|e| format!("{}: {e}", receiving.path.display()))
        };
        if result.is_err() {
            self.forget(data.file);
        }
        result
    }

    /// The file is whole: closes it, and opens it if the host asked to.
    ///
    /// # Errors
    ///
    /// When the file was cut short or cannot be written out.
    pub fn end(&mut self, file: u32) -> Result<(FileSaved, Option<String>), String> {
        let mut receiving = self
            .files
            .remove(&file)
            .ok_or_else(|| format!("no file {file} is being sent"))?;
        let path = receiving.path.clone();
        if receiving.written != receiving.size {
            drop(receiving);
            let _ = fs::remove_file(&path);
            return Err(format!("{}: cut short", path.display()));
        }
        if let Err(e) = receiving.out.flush() {
            drop(receiving);
            let _ = fs::remove_file(&path);
            return Err(format!("{}: {e}", path.display()));
        }
        let opening = if receiving.open {
            Some((self.opener)(&path))
        } else {
            None
        };
        let saved = FileSaved {
            file,
            path: path.to_string_lossy().into_owned(),
            opened: matches!(opening, Some(Ok(()))),
        };
        Ok((saved, opening.and_then(Result::err)))
    }

    fn forget(&mut self, file: u32) {
        if let Some(receiving) = self.files.remove(&file) {
            let path = receiving.path.clone();
            drop(receiving);
            let _ = fs::remove_file(path);
        }
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        let unfinished: Vec<u32> = self.files.keys().copied().collect();
        for file in unfinished {
            self.forget(file);
        }
    }
}

mod name;
#[cfg(test)]
mod tests;

use name::{file_name, numbered};
