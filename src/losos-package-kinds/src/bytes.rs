//! Little-endian numbers and pieces of a file, none of it trusted.

use std::{fs::File, os::unix::fs::FileExt as _};

/// A piece of a file, held in memory.
#[derive(Clone, Copy, Debug)]
pub struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// `length` bytes of `file` from `at` on, or as many as there are.
    pub fn read(file: &File, at: u64, length: usize) -> Vec<u8> {
        let mut piece = vec![0; length];
        let mut have = 0;
        while have < length {
            match file.read_at(&mut piece[have..], at.saturating_add(have as u64)) {
                Ok(more) if more > 0 => have += more,
                _ => break,
            }
        }
        piece.truncate(have);
        piece
    }

    /// The number of `N` bytes that starts at `at`.
    pub fn number<const N: usize>(self, at: usize) -> Option<u64> {
        let bytes = self.0.get(at..at.checked_add(N)?)?;
        let add = |sum, &byte| sum << 8 | u64::from(byte);
        Some(bytes.iter().rev().fold(0, add))
    }

    pub fn length(self, at: usize) -> Option<usize> {
        usize::try_from(self.number::<2>(at)?).ok()
    }

    pub fn has(self, at: usize, bytes: &[u8]) -> bool {
        self.0.get(at..).is_some_and(|rest| rest.starts_with(bytes))
    }
}
