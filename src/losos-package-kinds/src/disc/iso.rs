//! ISO 9660, the list that every CD has, and Joliet, its form with long
//! names.

use std::fs::File;

use super::{Disc, Listing, Node};
use crate::bytes::Bytes;

/// A folder's list: its first sector, and its length.
pub(super) type Extent = (u64, usize);

/// A disc, by where its top folder is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Iso {
    root: Extent,
    /// Whether its names have two bytes for each letter.
    is_joliet: bool,
}

impl Iso {
    fn extent(record: Bytes) -> Option<Extent> {
        let length = usize::try_from(record.number::<4>(10)?).ok()?;
        Some((record.number::<4>(2)?, length.min(Disc::longest())))
    }

    /// The name in a record, without the version after it.
    fn name(&self, bytes: &[u8]) -> String {
        let name = if self.is_joliet {
            let (pairs, _) = bytes.as_chunks::<2>();
            let letters = pairs.iter().copied().map(u16::from_be_bytes);
            String::from_utf16_lossy(&letters.collect::<Vec<_>>())
        } else {
            String::from_utf8_lossy(bytes).into_owned()
        };
        let plain = name.split_once(';').map_or(&*name, |(plain, _)| plain);
        plain.trim_end_matches('.').to_owned()
    }

    /// The first record of `list`, unless it is the end of a sector.
    fn node(&self, list: &[u8]) -> Option<Node<Extent>> {
        let record = Bytes::new(list);
        let length = usize::try_from(record.number::<1>(32)?).ok()?;
        let name = list.get(33..33 + length)?;
        // The folder itself, and the one above it.
        if matches!(name, [0 | 1]) {
            return None;
        }
        let is_folder = record.number::<1>(25)? & 2 != 0;
        let folder = if is_folder {
            Self::extent(record)
        } else {
            None
        };
        Some(Node {
            name: self.name(name),
            folder,
        })
    }
}

impl Listing for Iso {
    type Place = Extent;

    fn of(file: &File) -> Option<Self> {
        let mut found = None;
        for sector in 16..48 {
            let sector = Bytes::read(file, sector * Disc::sector(), 2048);
            let fields = Bytes::new(&sector);
            if !fields.has(1, b"CD001") {
                break;
            }
            let is_joliet = fields.has(88, b"%/");
            let root = || Self::extent(Bytes::new(sector.get(156..190)?));
            match fields.number::<1>(0)? {
                1 => {
                    found = root().map(|root| Self {
                        root,
                        is_joliet: false,
                    });
                }
                2 if is_joliet => {
                    if let Some(root) = root() {
                        return Some(Self { root, is_joliet });
                    }
                }
                255 => break,
                _ => {}
            }
        }
        found
    }

    fn root(&self) -> Extent {
        self.root
    }

    fn list(&self, file: &File, (at, length): &Extent) -> Vec<Node<Extent>> {
        let list = Bytes::read(file, at * Disc::sector(), *length);
        let mut nodes = Vec::new();
        // No record goes over the end of a sector, and nothing follows the
        // last one in it.
        for sector in list.chunks(2048) {
            let mut left = sector;
            while let Some(length) = left.first().filter(|length| **length > 0) {
                nodes.extend(self.node(left));
                left = left.get(usize::from(*length)..).unwrap_or_default();
            }
        }
        nodes
    }
}
