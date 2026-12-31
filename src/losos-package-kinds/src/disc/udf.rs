//! UDF, the list of files on DVDs and on Microsoft's own images.

use std::fs::File;

use super::{Disc, Listing, Node};
use crate::bytes::Bytes;

/// A disc, by where its files begin and which block has its top folder.
#[derive(Clone, Copy, Debug)]
pub(super) struct Udf {
    start: u64,
    root: u64,
}

impl Udf {
    /// A sector, if it is of the kind that `tag` says.
    fn tagged(file: &File, sector: u64, tag: u64) -> Option<Vec<u8>> {
        let sector = Bytes::read(file, sector.checked_mul(Disc::sector())?, 2048);
        let is_so = Bytes::new(&sector).number::<2>(0)? == tag;
        is_so.then_some(sector)
    }

    /// The pieces that a file's entry says it is in: their blocks and lengths.
    fn pieces(entry: Bytes, from: usize, length: usize, step: usize) -> Vec<(u64, usize)> {
        let all = (from..from.saturating_add(length)).step_by(step);
        let piece = |at: usize| {
            // The two highest bits say whether the piece was ever written.
            let length = entry.number::<4>(at)? & 0x3fff_ffff;
            Some((entry.number::<4>(at + 4)?, usize::try_from(length).ok()?))
        };
        all.map_while(piece)
            .filter(|(_, length)| *length > 0)
            .collect()
    }

    /// What is in the file whose entry is at `block`.
    fn content(&self, file: &File, block: u64) -> Option<Vec<u8>> {
        let at = self.start.checked_add(block)?;
        let (entry, lengths) = Self::tagged(file, at, 261)
            .map(|entry| (entry, 168))
            .or_else(|| Some((Self::tagged(file, at, 266)?, 208)))?;
        let fields = Bytes::new(&entry);
        let number = |at| usize::try_from(fields.number::<4>(at)?).ok();
        let from = lengths + 8 + number(lengths)?.min(2048);
        let length = number(lengths + 4)?.min(2048);
        let step = match fields.number::<2>(34)? & 7 {
            0 => 8,
            1 => 16,
            // It is small enough to be in the entry.
            3 => return entry.get(from..from + length).map(<[u8]>::to_vec),
            _ => return None,
        };
        let mut content = Vec::new();
        for (block, length) in Self::pieces(fields, from, length, step) {
            let most = Disc::longest() - content.len();
            let at = self.start.checked_add(block)?.checked_mul(Disc::sector())?;
            content.extend(Bytes::read(file, at, length.min(most)));
        }
        Some(content)
    }

    fn name(bytes: &[u8]) -> String {
        match bytes.split_first() {
            Some((16, wide)) => {
                let (pairs, _) = wide.as_chunks::<2>();
                let letters = pairs.iter().copied().map(u16::from_be_bytes);
                String::from_utf16_lossy(&letters.collect::<Vec<_>>())
            }
            Some((_, narrow)) => narrow.iter().copied().map(char::from).collect(),
            None => String::new(),
        }
    }

    /// The first file of `list`, unless it was removed or is the folder above,
    /// and what follows it.
    fn first(list: &[u8]) -> Option<(Option<Node<u64>>, &[u8])> {
        let fields = Bytes::new(list);
        if fields.number::<2>(0)? != 257 {
            return None;
        }
        let traits = fields.number::<1>(18)?;
        let length = usize::try_from(fields.number::<1>(19)?).ok()?;
        let from = 38 + fields.length(36)?;
        let name = Self::name(list.get(from..from + length)?);
        let next = (from + length).next_multiple_of(4);
        let node = Node {
            name,
            folder: (traits & 2 != 0).then(|| fields.number::<4>(24)).flatten(),
        };
        let is_there = traits & (4 | 8) == 0;
        Some((
            is_there.then_some(node),
            list.get(next..).unwrap_or_default(),
        ))
    }
}

impl Listing for Udf {
    type Place = u64;

    fn of(file: &File) -> Option<Self> {
        let anchor = Self::tagged(file, 256, 2)?;
        let at = Bytes::new(&anchor).number::<4>(20)?;
        let (mut start, mut volume) = (None, None);
        for sector in at..at + 32 {
            let sector = Bytes::read(file, sector * Disc::sector(), 2048);
            let fields = Bytes::new(&sector);
            match fields.number::<2>(0)? {
                5 => start = fields.number::<4>(188),
                6 => volume = fields.number::<4>(252),
                8 => break,
                _ => {}
            }
        }
        let start = start?;
        let files = Self::tagged(file, start.checked_add(volume?)?, 256)?;
        let root = Bytes::new(&files).number::<4>(404)?;
        Some(Self { start, root })
    }

    fn root(&self) -> u64 {
        self.root
    }

    fn list(&self, file: &File, folder: &u64) -> Vec<Node<u64>> {
        let content = self.content(file, *folder).unwrap_or_default();
        let mut nodes = Vec::new();
        let mut left = &content[..];
        while let Some((node, rest)) = Self::first(left) {
            nodes.extend(node);
            left = rest;
        }
        nodes
    }
}
