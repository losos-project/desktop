//! What a qcow2 image says it is a layer over. Only believed of a
//! disk that libvirt kept: here that is written in the machine's definition
//! instead, since who can write an image can write any name there.

use std::{fs::File, os::unix::fs::FileExt, path::Path};

use crate::{Error, Result, definition::Image};

/// The start of a qcow2 image.
pub struct Qcow2 {
    under: Option<(String, Option<Image>)>,
}

impl Qcow2 {
    /// The file it is a layer over, and that one's format where it says it.
    #[must_use]
    pub fn under(self) -> Option<(String, Option<Image>)> {
        self.under
    }

    /// The first four bytes of every qcow2 image.
    const fn magic() -> [u8; 4] {
        *b"QFI\xfb"
    }
    /// The part of the header after which the name of a format stands.
    const fn names_format() -> u32 {
        0xe279_2aca
    }
    /// The bit for an image whose contents are in another file altogether.
    const fn elsewhere() -> u64 {
        1 << 2
    }

    /// How the image at `path` is written.
    ///
    /// # Errors
    /// It is not readable.
    pub fn format(path: &Path) -> Result<Image> {
        let file = File::open(path).map_err(Error::file(path.display()))?;
        let mut magic = [0; 4];
        let whole = file.read_exact_at(&mut magic, 0).is_ok();
        Ok(if whole && magic == Qcow2::magic() {
            Image::Qcow2
        } else {
            Image::Raw
        })
    }

    /// Reads the start of the image at `path`.
    ///
    /// # Errors
    /// It is no such image, or a part of it is in another file.
    pub fn read(path: &Path) -> Result<Qcow2> {
        let broken = || Error::Conflict(format!("{} is no whole qcow2 image", path.display()));
        let file = File::open(path).map_err(Error::file(path.display()))?;
        let mut start = vec![0; 4096];
        let filled = file.read_at(&mut start, 0);
        start.truncate(filled.map_err(Error::file(path.display()))?);
        let short = |at: usize| {
            let bytes = start.get(at..at + 4)?.try_into().ok()?;
            Some(u32::from_be_bytes(bytes))
        };
        let long = |at: usize| {
            let bytes = start.get(at..at + 8)?.try_into().ok()?;
            Some(u64::from_be_bytes(bytes))
        };
        let version = short(4).ok_or_else(broken)?;
        if !start.starts_with(&Qcow2::magic()) || !matches!(version, 2 | 3) {
            return Err(broken());
        }
        let mut at = 72;
        if version == 3 {
            if long(72).ok_or_else(broken)? & Qcow2::elsewhere() != 0 {
                return Err(broken());
            }
            at = short(100).ok_or_else(broken)? as usize;
        }
        let place = long(8).ok_or_else(broken)?;
        if place == 0 {
            return Ok(Qcow2 { under: None });
        }
        let mut name = vec![0; short(16).ok_or_else(broken)?.min(1023) as usize];
        file.read_exact_at(&mut name, place)
            .map_err(Error::file(path.display()))?;
        let name = String::from_utf8(name).map_err(|_| broken())?;
        // Then parts of a kind and a length each, in steps of eight bytes.
        let mut format = None;
        while let (Some(kind), Some(length)) = (short(at), short(at + 4)) {
            let length = length as usize;
            if kind == 0 || length > start.len() {
                break;
            }
            if kind == Qcow2::names_format() {
                let written = start.get(at + 8..at + 8 + length).ok_or_else(broken)?;
                let written = str::from_utf8(written).map_err(|_| broken())?;
                format = Some(Image::read(written)?);
            }
            at += 8 + length.next_multiple_of(8);
        }
        Ok(Qcow2 {
            under: Some((name, format)),
        })
    }
}
