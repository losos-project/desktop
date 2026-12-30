//! Finding files in Apple's archive, a zip of 5 to 11 GB, from its
//! directory at the end, without downloading the rest.

use crate::{firmware::Member, range::Remote};

/// Where a file is in the archive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Entry {
    start: u64,
    packed: u64,
    size: u64,
    checksum: u32,
    is_compressed: bool,
}

impl Entry {
    pub const fn start(self) -> u64 {
        self.start
    }

    /// The bytes it takes up in the archive.
    pub const fn packed(self) -> u64 {
        self.packed
    }

    /// The size and checksum of the file itself.
    pub const fn whole(self) -> (u64, u32) {
        (self.size, self.checksum)
    }

    pub const fn is_compressed(self) -> bool {
        self.is_compressed
    }
}

/// The archive's directory, read from its end.
pub struct Archive {
    remote: Remote,
    directory: Vec<u8>,
}

/// Little-endian numbers at a place in the archive's own records.
#[derive(Clone, Copy)]
struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn number<const N: usize>(self, at: usize) -> Option<u64> {
        let bytes = self.0.get(at..at.checked_add(N)?)?;
        Some(
            bytes
                .iter()
                .rev()
                .fold(0, |sum, &byte| sum << 8 | u64::from(byte)),
        )
    }

    fn length(self, at: usize) -> Option<usize> {
        usize::try_from(self.number::<2>(at)?).ok()
    }
}

impl Archive {
    pub fn open(remote: Remote) -> Result<Self, String> {
        // The end that is sure to hold the closing records.
        let end = 65_536;
        let tail = remote.read(&format!("-{end}"), end)?;
        let (start, size) = Self::directory(remote, &tail)?;
        // More than any of Apple's directories.
        let longest = 16 << 20;
        if size == 0 || size > longest {
            return Err(Self::broken());
        }
        let length = usize::try_from(size).map_err(|error| error.to_string())?;
        let directory = remote.read(&format!("{start}-{}", start + size - 1), length)?;
        Ok(Self { remote, directory })
    }

    fn broken() -> String {
        "Apple's archive is not laid out as expected".to_owned()
    }

    /// Where the directory starts, and its size.
    fn directory(remote: Remote, tail: &[u8]) -> Result<(u64, u64), String> {
        let end = tail
            .windows(4)
            .rposition(|four| four == b"PK\x05\x06")
            .ok_or_else(Self::broken)?;
        let fields = Fields(tail);
        let small = (fields.number::<4>(end + 16), fields.number::<4>(end + 12));
        let (Some(start), Some(size)) = small else {
            return Err(Self::broken());
        };
        if start != u64::from(u32::MAX) && size != u64::from(u32::MAX) {
            return Ok((start, size));
        }
        // An archive of over 4 GB has a larger record, and this points at it.
        let locator = end.checked_sub(20).ok_or_else(Self::broken)?;
        if tail.get(locator..locator + 4) != Some(b"PK\x06\x07") {
            return Err(Self::broken());
        }
        let at = fields.number::<8>(locator + 8).ok_or_else(Self::broken)?;
        let record = remote.read(&format!("{at}-{}", at + 55), 56)?;
        let fields = Fields(&record);
        match (fields.number::<8>(48), fields.number::<8>(40)) {
            (Some(start), Some(size)) if record.starts_with(b"PK\x06\x06") => Ok((start, size)),
            _ => Err(Self::broken()),
        }
    }

    /// Where `member` is, if it is what this program knows it as.
    pub fn find(&self, member: Member) -> Result<Entry, String> {
        let entry = Self::search(&self.directory, member.name())
            .filter(|entry| entry.packed == member.packed())
            .ok_or_else(|| format!("{} is not in Apple's archive", member.name()))?;
        // The data starts after a second copy of the name, of its own length.
        let start = entry.start;
        let local = self.remote.read(&format!("{start}-{}", start + 29), 30)?;
        let fields = Fields(&local);
        match (fields.number::<2>(26), fields.number::<2>(28)) {
            (Some(name), Some(extra)) if local.starts_with(b"PK\x03\x04") => Ok(Entry {
                start: start + 30 + name + extra,
                ..entry
            }),
            _ => Err(Self::broken()),
        }
    }

    /// The directory's line for `name`, whose `start` is its local header.
    fn search(mut directory: &[u8], name: &str) -> Option<Entry> {
        while directory.starts_with(b"PK\x01\x02") {
            let fields = Fields(directory);
            let named = fields.length(28)?;
            let extra = fields.length(30)?;
            let next = 46 + named + extra + fields.length(32)?;
            if directory.get(46..46 + named)? == name.as_bytes() {
                return Self::entry(directory, directory.get(46 + named..46 + named + extra)?);
            }
            directory = directory.get(next..)?;
        }
        None
    }

    fn entry(line: &[u8], mut extra: &[u8]) -> Option<Entry> {
        let fields = Fields(line);
        let mut sizes = [
            fields.number::<4>(24)?,
            fields.number::<4>(20)?,
            fields.number::<4>(42)?,
        ];
        // The ones that do not fit are in a field of their own, in order.
        while let (Some(kind), Some(length)) = (Fields(extra).length(0), Fields(extra).length(2)) {
            let field = extra.get(4..4 + length)?;
            if kind == 1 {
                let large = sizes
                    .iter_mut()
                    .filter(|size| **size == u64::from(u32::MAX));
                for (index, size) in large.enumerate() {
                    *size = Fields(field).number::<8>(index * 8)?;
                }
            }
            extra = &extra[4 + length..];
        }
        let [size, packed, start] = sizes;
        let method = fields.number::<2>(10)?;
        (method == 0 || method == 8).then_some(Entry {
            start,
            packed,
            size,
            checksum: u32::try_from(fields.number::<4>(16)?).ok()?,
            is_compressed: method == 8,
        })
    }
}

#[cfg(test)]
mod tests;
