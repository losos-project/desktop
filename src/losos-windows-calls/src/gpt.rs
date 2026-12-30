//! A GPT's header and entries, as the disk driver's layout calls have them.

use std::ops::Range;

use windows_sys::Win32::System::Ioctl::{
    DRIVE_LAYOUT_INFORMATION_EX, DRIVE_LAYOUT_INFORMATION_GPT, PARTITION_INFORMATION_EX,
    PARTITION_INFORMATION_GPT, PARTITION_STYLE_GPT,
};
use windows_sys::core::GUID;

/// What a GPT says of its disk. It goes back as it was read when a new table
/// is written.
#[derive(Clone, Copy)]
pub struct GptHeader(DRIVE_LAYOUT_INFORMATION_EX);

impl GptHeader {
    /// `raw`, when it is a GPT's.
    pub(crate) fn new(raw: DRIVE_LAYOUT_INFORMATION_EX) -> Option<Self> {
        (raw.PartitionStyle == PARTITION_STYLE_GPT.cast_unsigned()).then_some(Self(raw))
    }

    /// How many entries the driver gave with it.
    pub(crate) fn count(&self) -> usize {
        self.0.PartitionCount as usize
    }

    /// The same header for `count` entries.
    pub(crate) fn counting(mut self, count: u32) -> DRIVE_LAYOUT_INFORMATION_EX {
        self.0.PartitionCount = count;
        self.0
    }

    fn gpt(&self) -> DRIVE_LAYOUT_INFORMATION_GPT {
        // SAFETY: `new` takes only a GPT's header, whose union holds this.
        unsafe { self.0.Anonymous.Gpt }
    }

    /// Where the space partitions can use starts, in bytes.
    #[must_use]
    pub fn usable_start(&self) -> u64 {
        self.gpt().StartingUsableOffset.cast_unsigned()
    }

    /// How long that space is, in bytes.
    #[must_use]
    pub fn usable_size(&self) -> u64 {
        self.gpt().UsableLength.cast_unsigned()
    }

    /// The most partitions the table has room for.
    #[must_use]
    pub fn max_partitions(&self) -> u32 {
        self.gpt().MaxPartitionCount
    }
}

/// One entry of a GPT.
#[derive(Clone, Copy)]
pub struct Partition(PARTITION_INFORMATION_EX);

impl Partition {
    /// An entry to add to a table: a partition of type `kind` with the id
    /// `id`, at the bytes `place` of the disk.
    #[must_use]
    pub fn at(place: Range<u64>, kind: GUID, id: GUID) -> Self {
        let mut entry = PARTITION_INFORMATION_EX {
            PartitionStyle: PARTITION_STYLE_GPT,
            StartingOffset: place.start.cast_signed(),
            PartitionLength: place.end.saturating_sub(place.start).cast_signed(),
            RewritePartition: 1,
            ..PARTITION_INFORMATION_EX::default()
        };
        entry.Anonymous.Gpt = PARTITION_INFORMATION_GPT {
            PartitionType: kind,
            PartitionId: id,
            ..PARTITION_INFORMATION_GPT::default()
        };
        Self(entry)
    }

    /// The entry with the GPT attribute bits `attributes`.
    #[must_use]
    pub fn with_attributes(mut self, attributes: u64) -> Self {
        self.0.Anonymous.Gpt = PARTITION_INFORMATION_GPT {
            Attributes: attributes,
            ..self.gpt()
        };
        self
    }

    /// The entry with the label `label`, of which a GPT keeps 36 UTF-16
    /// units.
    #[must_use]
    pub fn with_label(mut self, label: &str) -> Self {
        let mut name = [0u16; 36];
        for (slot, unit) in name.iter_mut().zip(label.encode_utf16()) {
            *slot = unit;
        }
        self.0.Anonymous.Gpt = PARTITION_INFORMATION_GPT {
            Name: name,
            ..self.gpt()
        };
        self
    }

    /// An entry of a GPT, which `raw` is because its table's header says so.
    pub(crate) fn new(raw: PARTITION_INFORMATION_EX) -> Self {
        Self(raw)
    }

    pub(crate) fn raw(&self) -> PARTITION_INFORMATION_EX {
        self.0
    }

    pub(crate) fn is_used(&self) -> bool {
        self.0.PartitionLength > 0
    }

    fn gpt(&self) -> PARTITION_INFORMATION_GPT {
        // SAFETY: the driver's entries and `at`'s are zeroed before they
        // are filled, so the whole union is initialised, and this member is
        // all integers.
        unsafe { self.0.Anonymous.Gpt }
    }

    /// Its number in the table, from 1 on; 0 before Windows gave it one.
    #[must_use]
    pub fn number(&self) -> u32 {
        self.0.PartitionNumber
    }

    /// Where it starts on the disk, in bytes.
    #[must_use]
    pub fn start(&self) -> u64 {
        self.0.StartingOffset.cast_unsigned()
    }

    /// How long it is, in bytes.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.0.PartitionLength.cast_unsigned()
    }

    /// Its type.
    #[must_use]
    pub fn kind(&self) -> GUID {
        self.gpt().PartitionType
    }

    /// Its own id.
    #[must_use]
    pub fn id(&self) -> GUID {
        self.gpt().PartitionId
    }
}
