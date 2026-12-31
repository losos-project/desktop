//! The files and folders the other end has open.

use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read as _, Seek as _, SeekFrom, Write as _},
    path::PathBuf,
};

use crate::{folder::Folder, status::Status};

#[derive(Debug)]
pub enum Handle {
    File(OpenFile),
    Folder(Folder),
}

/// An open file, and where it is.
#[derive(Debug)]
pub struct OpenFile {
    file: File,
    path: PathBuf,
}

/// All of them, by the number the other end knows them by.
#[derive(Debug, Default)]
pub struct Handles {
    open: HashMap<u32, Handle>,
    last: u32,
}

impl OpenFile {
    pub const fn new(file: File, path: PathBuf) -> Self {
        Self { file, path }
    }

    /// The most of a file that goes in one answer.
    const fn piece() -> u32 {
        256 << 10
    }

    pub const fn file(&self) -> &File {
        &self.file
    }

    pub const fn path(&self) -> &PathBuf {
        &self.path
    }

    /// Only a file's end makes it shorter than what was asked for.
    pub fn read(&self, from: u64, length: u32) -> Result<Vec<u8>, Status> {
        let mut file = &self.file;
        file.seek(SeekFrom::Start(from))?;
        let mut data = Vec::new();
        file.take(length.min(Self::piece()).into())
            .read_to_end(&mut data)?;
        if data.is_empty() && length > 0 {
            return Err(Status::End);
        }
        Ok(data)
    }

    pub fn write(&self, at: u64, data: &[u8]) -> io::Result<()> {
        let mut file = &self.file;
        file.seek(SeekFrom::Start(at))?;
        file.write_all(data)
    }
}

impl Handles {
    /// More than a person's programs ever have open.
    const fn most() -> usize {
        4096
    }

    /// Keeps it, and says what the other end calls it.
    pub fn keep(&mut self, handle: Handle) -> Result<[u8; 4], Status> {
        if self.open.len() >= Self::most() {
            return Err(Status::Failed("too many open files".to_owned()));
        }
        self.last = self.last.wrapping_add(1);
        self.open.insert(self.last, handle);
        Ok(self.last.to_be_bytes())
    }

    fn number(text: &[u8]) -> Result<u32, Status> {
        let bytes = text.try_into().map_err(|_| Status::BadMessage)?;
        Ok(u32::from_be_bytes(bytes))
    }

    pub fn close(&mut self, name: &[u8]) -> Result<(), Status> {
        let closed = self.open.remove(&Self::number(name)?);
        closed.map(drop).ok_or(Status::BadMessage)
    }

    pub fn file(&self, name: &[u8]) -> Result<&OpenFile, Status> {
        match self.open.get(&Self::number(name)?) {
            Some(Handle::File(file)) => Ok(file),
            _ => Err(Status::BadMessage),
        }
    }

    pub fn folder(&mut self, name: &[u8]) -> Result<&mut Folder, Status> {
        match self.open.get_mut(&Self::number(name)?) {
            Some(Handle::Folder(folder)) => Ok(folder),
            _ => Err(Status::BadMessage),
        }
    }
}
