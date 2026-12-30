//! A drive letter's volume: the disk it is on, and its free space.

use std::fs::OpenOptions;
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
};
use windows_sys::Win32::System::Ioctl::{DISK_EXTENT, VOLUME_DISK_EXTENTS};

use crate::buffer::Buffer;
use crate::call::Call;
use crate::device::Device;

/// Where a volume, or a part of it, is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    disk: u32,
    start: u64,
}

impl Extent {
    /// The disk's number.
    #[must_use]
    pub fn disk(&self) -> u32 {
        self.disk
    }

    /// Where it starts there, in bytes.
    #[must_use]
    pub fn start(&self) -> u64 {
        self.start
    }
}

/// The places a volume is spread over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extents {
    count: u32,
    first: Extent,
}

impl Extents {
    /// How many there are.
    #[must_use]
    pub fn count(&self) -> u32 {
        self.count
    }

    /// The first of them.
    #[must_use]
    pub fn first(&self) -> Extent {
        self.first
    }
}

/// An open volume, which can be asked about but not read.
#[derive(Debug)]
pub struct Volume(Device);

impl Volume {
    /// Opens the volume at `drive`, such as `C:`.
    ///
    /// # Errors
    /// When there is none.
    pub fn open(drive: &str) -> io::Result<Self> {
        Device::open(drive, OpenOptions::new().access_mode(0)).map(Self)
    }

    /// Which disks the volume is on, and where.
    ///
    /// # Errors
    /// When Windows does not say.
    pub fn extents(&self) -> io::Result<Extents> {
        let room = size_of::<VOLUME_DISK_EXTENTS>() + 8 * size_of::<DISK_EXTENT>();
        let mut out = Buffer::zeroed(room);
        self.0.ask(IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &mut out)?;
        let extents: VOLUME_DISK_EXTENTS = out.read(0).ok_or(io::ErrorKind::InvalidData)?;
        let [first] = extents.Extents;
        Ok(Extents {
            count: extents.NumberOfDiskExtents,
            first: Extent {
                disk: first.DiskNumber,
                start: first.StartingOffset.cast_unsigned(),
            },
        })
    }

    /// The space this user can still fill on the volume `path` is on, in
    /// bytes.
    ///
    /// # Errors
    /// When Windows does not say.
    pub fn free_space(path: &Path) -> io::Result<u64> {
        let path = Call::wide(path);
        let mut free = 0u64;
        // SAFETY: the path ends in 0 and `free` is valid for the call; the
        // other outputs may be null.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                path.as_ptr(),
                &raw mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            Err(Call::error())
        } else {
            Ok(free)
        }
    }
}
