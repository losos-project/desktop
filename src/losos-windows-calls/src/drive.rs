//! A physical disk: its geometry, and reading and writing its partition
//! table.

use std::fs::{File, OpenOptions};
use std::io;
use std::mem::offset_of;

use windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows_sys::Win32::System::Ioctl::{
    DISK_GEOMETRY_EX, DRIVE_LAYOUT_INFORMATION_EX, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_DISK_GET_DRIVE_LAYOUT_EX, IOCTL_DISK_SET_DRIVE_LAYOUT_EX, IOCTL_DISK_UPDATE_PROPERTIES,
    PARTITION_INFORMATION_EX,
};

use crate::buffer::Buffer;
use crate::device::Device;
use crate::gpt::{GptHeader, Partition};

/// How a disk is divided and how large it is, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    sector: u64,
    size: u64,
}

impl Geometry {
    /// One sector, the least that can be read or written.
    #[must_use]
    pub fn sector(&self) -> u64 {
        self.sector
    }

    /// The whole disk.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.size
    }
}

/// An open `\\.\PhysicalDriveN`.
#[derive(Debug)]
pub struct PhysicalDrive(Device);

impl PhysicalDrive {
    /// Where entry `index` starts in what the layout calls take and give.
    fn entry_at(index: usize) -> usize {
        offset_of!(DRIVE_LAYOUT_INFORMATION_EX, PartitionEntry)
            + index * size_of::<PARTITION_INFORMATION_EX>()
    }

    /// Opens disk `number` for reading and writing.
    ///
    /// # Errors
    /// When there is no such disk, or this user may not open it.
    pub fn open(number: u32) -> io::Result<Self> {
        let name = format!("PhysicalDrive{number}");
        Device::open(&name, OpenOptions::new().read(true).write(true)).map(Self)
    }

    /// The open disk once more, to read and write its sectors.
    ///
    /// # Errors
    /// When Windows gives no second handle.
    pub fn file(&self) -> io::Result<File> {
        self.0.file().try_clone()
    }

    /// The disk's geometry.
    ///
    /// # Errors
    /// When the driver does not say.
    pub fn geometry(&self) -> io::Result<Geometry> {
        let mut out = Buffer::zeroed(size_of::<DISK_GEOMETRY_EX>() + 256);
        self.0.ask(IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &mut out)?;
        let geometry: DISK_GEOMETRY_EX = out.read(0).ok_or(io::ErrorKind::InvalidData)?;
        Ok(Geometry {
            sector: u64::from(geometry.Geometry.BytesPerSector),
            size: geometry.DiskSize.cast_unsigned(),
        })
    }

    /// The disk's partition table as it is now, without the entries nothing
    /// uses. `None` when it is not GPT.
    ///
    /// # Errors
    /// When the table cannot be read.
    pub fn read_gpt(&self) -> io::Result<Option<(GptHeader, Vec<Partition>)>> {
        let mut room = 128;
        let out = loop {
            let mut out = Buffer::zeroed(Self::entry_at(room));
            match self.0.ask(IOCTL_DISK_GET_DRIVE_LAYOUT_EX, &mut out) {
                Ok(()) => break out,
                Err(e) if e.raw_os_error() == Some(ERROR_INSUFFICIENT_BUFFER.cast_signed()) => {
                    room *= 2;
                }
                Err(e) => return Err(e),
            }
        };
        let header = out.read(0).ok_or(io::ErrorKind::InvalidData)?;
        let Some(header) = GptHeader::new(header) else {
            return Ok(None);
        };
        let mut partitions = Vec::new();
        for index in 0..header.count() {
            let entry = out.read(Self::entry_at(index));
            let partition = Partition::new(entry.ok_or(io::ErrorKind::InvalidData)?);
            // Unused GPT slots come back as zero-length entries.
            if partition.is_used() {
                partitions.push(partition);
            }
        }
        Ok(Some((header, partitions)))
    }

    /// Replaces the disk's partition table with `partitions`, on the disk
    /// `header` was read from.
    ///
    /// # Errors
    /// When Windows does not take the table.
    pub fn write_gpt(&self, header: &GptHeader, partitions: &[Partition]) -> io::Result<()> {
        let count = u32::try_from(partitions.len()).map_err(io::Error::other)?;
        // The header has room for one entry even when there is none.
        let mut input = Buffer::zeroed(Self::entry_at(partitions.len().max(1)));
        input.write(0, header.counting(count));
        for (index, partition) in partitions.iter().enumerate() {
            input.write(Self::entry_at(index), partition.raw());
        }
        let len = Self::entry_at(partitions.len());
        self.0
            .tell(IOCTL_DISK_SET_DRIVE_LAYOUT_EX, Some((&input, len)))
    }

    /// Has Windows read the disk's partition table again.
    ///
    /// # Errors
    /// When the driver refuses.
    pub fn update_properties(&self) -> io::Result<()> {
        self.0.tell(IOCTL_DISK_UPDATE_PROPERTIES, None)
    }
}
