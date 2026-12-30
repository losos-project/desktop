//! A disk's GPT as the disk driver's layout calls give it.
use losos_windows_calls::{GptHeader, Partition};

use super::{from_guid, to_guid};
use crate::guid::{Guid, types};
use crate::layout::{NewPartition, Region};

#[derive(Clone)]
pub struct Layout {
    pub(super) header: GptHeader,
    pub entries: Vec<Partition>,
}

impl Layout {
    #[must_use]
    pub fn usable(&self) -> Region {
        let start = self.header.usable_start();
        Region {
            start,
            end: start + self.header.usable_size(),
        }
    }

    #[must_use]
    pub fn type_of(entry: &Partition) -> Guid {
        from_guid(entry.kind())
    }

    #[must_use]
    pub fn uuid_of(entry: &Partition) -> Guid {
        from_guid(entry.id())
    }

    #[must_use]
    pub fn at(&self, offset: u64) -> Option<&Partition> {
        self.entries.iter().find(|e| e.start() == offset)
    }

    #[must_use]
    pub fn esp(&self) -> Option<&Partition> {
        self.entries.iter().find(|e| Self::type_of(e) == types::ESP)
    }

    /// The free space directly behind the partition at `offset`.
    #[must_use]
    pub fn free_behind(&self, offset: u64) -> Option<Region> {
        let part = self.at(offset)?;
        let start = part.start() + part.size();
        let end = self
            .entries
            .iter()
            .map(Partition::start)
            .filter(|&s| s >= start)
            .min()
            .unwrap_or(self.usable().end);
        Some(Region { start, end })
    }
}

pub(super) fn entry_for(part: &NewPartition) -> Partition {
    Partition::at(
        part.start..part.end(),
        to_guid(part.type_guid),
        to_guid(part.uuid),
    )
    .with_attributes(part.attributes)
    .with_label(&part.label)
}
