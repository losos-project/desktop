//! What a downloaded file is, by its first bytes. A guest goes by the end of
//! a file's name, and an address often has none.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub struct Sniff;

impl Sniff {
    /// The ending the file should have, or the one its address has.
    pub fn ending(file: &Path, url: &str) -> String {
        let (start, end) = Self::ends(file).unwrap_or_default();
        let known = if start.starts_with(b"xar!") {
            "pkg"
        } else if end.starts_with(b"koly") {
            "dmg"
        } else if start.starts_with(b"MZ") {
            "exe"
        } else if start.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
            "msi"
        } else {
            ""
        };
        let named = Self::named(url);
        // An archive's own bytes do not say whether it is an MSIX package,
        // so there the address knows better.
        if !known.is_empty() {
            known.to_owned()
        } else if named.is_empty() && start.starts_with(b"PK") {
            "zip".to_owned()
        } else {
            named
        }
    }

    /// The first bytes, and those where a disk image's trailer starts.
    fn ends(path: &Path) -> std::io::Result<([u8; 8], [u8; 8])> {
        let mut file = File::open(path)?;
        let (mut start, mut end) = ([0; 8], [0; 8]);
        file.read_exact(&mut start)?;
        if file.metadata()?.len() >= 512 {
            file.seek(SeekFrom::End(-512))?;
            file.read_exact(&mut end)?;
        }
        Ok((start, end))
    }

    fn named(url: &str) -> String {
        let path = url.split(['?', '#']).next().unwrap_or(url);
        let name = path.rsplit('/').next().unwrap_or(path);
        match name.rsplit_once('.') {
            Some((_, ending))
                if (2..=10).contains(&ending.len())
                    && ending.chars().all(|c| c.is_ascii_alphanumeric())
                    && ending.chars().any(|c| c.is_ascii_alphabetic()) =>
            {
                ending.to_ascii_lowercase()
            }
            _ => String::new(),
        }
    }
}
