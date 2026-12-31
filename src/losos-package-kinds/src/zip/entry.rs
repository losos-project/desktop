//! One file in a zip archive.

use std::fs::File;

use miniz_oxide::inflate::decompress_to_vec_with_limit;

use crate::bytes::Bytes;

#[derive(Clone, Debug)]
pub struct Entry {
    name: String,
    method: u64,
    packed: u64,
    at: u64,
}

impl Entry {
    /// The most that is unpacked of a file, and more than an app's own
    /// description has.
    const fn most() -> usize {
        1 << 20
    }

    /// The first one of `directory`, and what follows it.
    pub fn first(directory: &[u8]) -> Option<(Self, &[u8])> {
        let fields = Bytes::new(directory);
        if !fields.has(0, b"PK\x01\x02") {
            return None;
        }
        let name = 46 + fields.length(28)?;
        let next = name + fields.length(30)? + fields.length(32)?;
        let entry = Self {
            name: String::from_utf8_lossy(directory.get(46..name)?).into_owned(),
            method: fields.number::<2>(10)?,
            packed: fields.number::<4>(20)?,
            at: fields.number::<4>(42)?,
        };
        Some((entry, directory.get(next..)?))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// What is in it, unless it is broken, long or packed in a rare way.
    pub fn content(&self, file: &File) -> Option<Vec<u8>> {
        let packed = usize::try_from(self.packed).ok()?;
        let head = Bytes::read(file, self.at, 30);
        let fields = Bytes::new(&head);
        if packed > Self::most() || !fields.has(0, b"PK\x03\x04") {
            return None;
        }
        let start = 30 + fields.length(26)? + fields.length(28)?;
        let bytes = Bytes::read(file, self.at + start as u64, packed);
        match self.method {
            0 => Some(bytes),
            8 => decompress_to_vec_with_limit(&bytes, Self::most()).ok(),
            _ => None,
        }
    }
}
