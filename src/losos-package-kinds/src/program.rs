//! What a Windows program says of itself at its start.

use std::fs::File;

use crate::bytes::Bytes;

/// What a file that starts with `MZ` is to a Windows 11 for x86-64.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Program {
    /// A program with a window or for the console.
    Runs,
    /// Code that programs load.
    Library,
    /// For a processor that Windows here does not have.
    OtherProcessor,
    /// A driver, or a program for a PC's firmware.
    NotForPeople,
    /// For DOS or a 16-bit Windows.
    TooOld,
}

impl Program {
    pub fn of(file: &File, head: &[u8]) -> Self {
        let header = Bytes::new(head)
            .number::<4>(0x3c)
            .map_or_else(Vec::new, |at| Bytes::read(file, at, 96));
        Self::from_header(Bytes::new(&header)).unwrap_or(Self::TooOld)
    }

    fn from_header(header: Bytes) -> Option<Self> {
        if !header.has(0, b"PE\0\0") {
            return None;
        }
        // i386 and amd64.
        let runs_here = matches!(header.number::<2>(4)?, 0x014c | 0x8664);
        let is_library = header.number::<2>(22)? & 0x2000 != 0;
        let has_people = matches!(header.number::<2>(92)?, 2 | 3);
        Some(match (is_library, has_people, runs_here) {
            (true, ..) => Self::Library,
            (_, false, _) => Self::NotForPeople,
            (_, _, false) => Self::OtherProcessor,
            _ => Self::Runs,
        })
    }
}
