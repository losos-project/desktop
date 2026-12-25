//! A disk's GPT as the disk driver's layout calls give it.
use windows_sys::Win32::System::Ioctl::{
    DRIVE_LAYOUT_INFORMATION_EX, PARTITION_INFORMATION_EX, PARTITION_INFORMATION_GPT,
    PARTITION_STYLE_GPT,
};

use super::{from_guid, to_guid};
use crate::guid::{Guid, types};
use crate::layout::{NewPartition, Region};

#[derive(Clone)]
pub struct Layout {
    pub(super) header: DRIVE_LAYOUT_INFORMATION_EX,
    pub entries: Vec<PARTITION_INFORMATION_EX>,
}

impl Layout {
    #[must_use]
    pub fn usable(&self) -> Region {
        // SAFETY: only GPT layouts get this far (read_layout checks).
        let gpt = unsafe { self.header.Anonymous.Gpt };
        let start = gpt.StartingUsableOffset.cast_unsigned();
        Region {
            start,
            end: start + gpt.UsableLength.cast_unsigned(),
        }
    }

    #[must_use]
    pub fn type_of(entry: &PARTITION_INFORMATION_EX) -> Guid {
        // SAFETY: as above, every entry of a GPT layout is a GPT entry.
        from_guid(&unsafe { entry.Anonymous.Gpt }.PartitionType)
    }

    #[must_use]
    pub fn uuid_of(entry: &PARTITION_INFORMATION_EX) -> Guid {
        // SAFETY: as above.
        from_guid(&unsafe { entry.Anonymous.Gpt }.PartitionId)
    }

    #[must_use]
    pub fn at(&self, offset: u64) -> Option<&PARTITION_INFORMATION_EX> {
        self.entries
            .iter()
            .find(|e| e.StartingOffset.cast_unsigned() == offset)
    }

    #[must_use]
    pub fn esp(&self) -> Option<&PARTITION_INFORMATION_EX> {
        self.entries.iter().find(|e| Self::type_of(e) == types::ESP)
    }

    /// The free space directly behind the partition at `offset`.
    #[must_use]
    pub fn free_behind(&self, offset: u64) -> Option<Region> {
        let part = self.at(offset)?;
        let start = (part.StartingOffset + part.PartitionLength).cast_unsigned();
        let end = self
            .entries
            .iter()
            .map(|e| e.StartingOffset.cast_unsigned())
            .filter(|&s| s >= start)
            .min()
            .unwrap_or(self.usable().end);
        Some(Region { start, end })
    }
}

pub(super) fn entry_for(part: &NewPartition) -> PARTITION_INFORMATION_EX {
    // SAFETY: zeroed is this struct's documented default.
    let mut e: PARTITION_INFORMATION_EX = unsafe { std::mem::zeroed() };
    e.PartitionStyle = PARTITION_STYLE_GPT;
    e.StartingOffset = part.start.cast_signed();
    e.PartitionLength = part.size.cast_signed();
    e.RewritePartition = 1;
    let mut name = [0u16; 36];
    for (slot, unit) in name.iter_mut().zip(part.label.encode_utf16()) {
        *slot = unit;
    }
    e.Anonymous.Gpt = PARTITION_INFORMATION_GPT {
        PartitionType: to_guid(part.type_guid),
        PartitionId: to_guid(part.uuid),
        Attributes: part.attributes,
        Name: name,
    };
    e
}
