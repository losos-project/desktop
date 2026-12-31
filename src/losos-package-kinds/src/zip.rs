//! The files in a zip archive, from its directory.

use std::fs::File;

mod entry;

use crate::bytes::Bytes;

use entry::Entry;

/// The names of what is in a zip.
#[derive(Clone, Debug, Default)]
pub struct Names(Vec<Entry>);

impl Names {
    /// The end that is sure to hold the closing records.
    const fn end() -> usize {
        66_000
    }

    /// More than the directory of any package. The largest apps have some
    /// hundred thousand files.
    const fn longest() -> u64 {
        64 << 20
    }

    pub fn of(file: &File, size: u64) -> Option<Self> {
        let from = size.saturating_sub(Self::end() as u64);
        let tail = Bytes::read(file, from, Self::end());
        let (start, length) = Self::directory(file, &tail)?;
        if length > Self::longest() || start.checked_add(length)? > size {
            return None;
        }
        let directory = Bytes::read(file, start, usize::try_from(length).ok()?);
        Some(Self::listed(&directory))
    }

    /// Where the directory starts, and its size.
    fn directory(file: &File, tail: &[u8]) -> Option<(u64, u64)> {
        let end = tail.windows(4).rposition(|four| four == b"PK\x05\x06")?;
        // Cut short, the archive is broken: the record has 22 bytes.
        tail.get(end..end + 22)?;
        let fields = Bytes::new(tail);
        let (start, size) = (fields.number::<4>(end + 16)?, fields.number::<4>(end + 12)?);
        let most = u64::from(u32::MAX);
        if start != most && size != most {
            return Some((start, size));
        }
        // An archive of over 4 GB has a larger record, and this points at it.
        let locator = end.checked_sub(20)?;
        if !fields.has(locator, b"PK\x06\x07") {
            return None;
        }
        let record = Bytes::read(file, fields.number::<8>(locator + 8)?, 56);
        let fields = Bytes::new(&record);
        let is_record = fields.has(0, b"PK\x06\x06");
        is_record.then_some((fields.number::<8>(48)?, fields.number::<8>(40)?))
    }

    fn listed(mut directory: &[u8]) -> Self {
        let mut names = Vec::new();
        while let Some((entry, rest)) = Entry::first(directory) {
            names.push(entry);
            directory = rest;
        }
        Self(names)
    }

    pub fn all(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(Entry::name)
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|one| one.name() == name)
    }

    pub fn fits(&self, pattern: &str) -> bool {
        self.find(pattern).is_some()
    }

    /// The first file whose name's parts are the ones of `pattern`, where a part that
    /// starts with `*` stands for any that ends as it does.
    pub fn find(&self, pattern: &str) -> Option<&Entry> {
        let same = |(part, wanted): (&str, &str)| match wanted.strip_prefix('*') {
            Some(end) => part.len() > end.len() && part.ends_with(end),
            None => part == wanted,
        };
        self.0.iter().find(|entry| {
            let name = entry.name();
            name.split('/').count() == pattern.split('/').count()
                && name.split('/').zip(pattern.split('/')).all(same)
        })
    }
}
