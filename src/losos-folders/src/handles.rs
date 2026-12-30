//! What the apps have open.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::FileExt;
use std::sync::{Arc, Mutex, PoisonError};

use fuser::{Errno, FileType};
use rustix::fs::Dir;

use crate::real::{Outcome, Real};

/// One name in a folder.
#[derive(Clone)]
pub struct Listed {
    pub number: u64,
    pub kind: FileType,
    pub name: OsString,
}

pub enum Handle {
    File(File),
    /// One of the person's folders, and its names as they were last read.
    Folder(File, Mutex<Arc<Vec<Listed>>>),
    /// A folder of this file system's own.
    Way(Arc<Vec<Listed>>),
}

impl Handle {
    pub fn file(&self) -> Outcome<&File> {
        match self {
            Self::File(file) | Self::Folder(file, _) => Ok(file),
            Self::Way(_) => Err(Errno::EISDIR),
        }
    }

    /// The folder's names. They are read when a program starts at the first
    /// one, so that the places of the rest hold.
    pub fn names(&self, from_start: bool) -> Outcome<Arc<Vec<Listed>>> {
        match self {
            Self::File(_) => Err(Errno::ENOTDIR),
            Self::Way(names) => Ok(Arc::clone(names)),
            Self::Folder(folder, names) => {
                let mut names = names.lock().unwrap_or_else(PoisonError::into_inner);
                if from_start {
                    *names = Arc::new(Self::list(folder)?);
                }
                Ok(Arc::clone(&names))
            }
        }
    }

    fn list(folder: &File) -> Outcome<Vec<Listed>> {
        let mut entries = Dir::read_from(folder).map_err(Real::errno)?;
        entries.rewind();
        entries
            .map(|entry| {
                let entry = entry.map_err(Real::errno)?;
                Ok(Listed {
                    number: entry.ino(),
                    kind: Real::kind(entry.file_type()),
                    name: OsString::from_vec(entry.file_name().to_bytes().to_vec()),
                })
            })
            .collect()
    }

    /// As much of `size` from `at` as there is: the kernel takes less for
    /// the end of the file.
    pub fn read(&self, at: u64, size: u32) -> Outcome<Vec<u8>> {
        let mut data = vec![0; usize::try_from(size).unwrap_or_default()];
        let mut done = 0;
        while done < data.len() {
            match self.file()?.read_at(&mut data[done..], at + done as u64) {
                Ok(0) => break,
                Ok(more) => done += more,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
        data.truncate(done);
        Ok(data)
    }

    pub fn write(&self, at: u64, data: &[u8]) -> Outcome<u32> {
        self.file()?.write_all_at(data, at)?;
        u32::try_from(data.len()).map_err(|_| Errno::EINVAL)
    }
}

#[derive(Default)]
pub struct Handles {
    open: HashMap<u64, Arc<Handle>>,
    last: u64,
}

impl Handles {
    pub fn add(&mut self, handle: Handle) -> u64 {
        self.last += 1;
        self.open.insert(self.last, Arc::new(handle));
        self.last
    }

    pub fn get(&self, number: u64) -> Outcome<Arc<Handle>> {
        self.open.get(&number).cloned().ok_or(Errno::EBADF)
    }

    pub fn close(&mut self, number: u64) -> Outcome<()> {
        self.open.remove(&number).map(drop).ok_or(Errno::EBADF)
    }
}
