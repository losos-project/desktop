//! Parts of a virtual machine's memory as one file, a dma-buf, which the
//! graphics card and other programs can take in without a copy.

use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

/// Bytes that lie side by side in the machine's memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stretch {
    offset: u64,
    size: u64,
}

impl Stretch {
    #[must_use]
    pub const fn new(offset: u64, size: u64) -> Self {
        Self { offset, size }
    }

    /// Whether `next` was right behind it, and is a part of it now.
    pub const fn join(&mut self, next: Self) -> bool {
        let joins = self.offset + self.size == next.offset;
        if joins {
            self.size += next.size;
        }
        joins
    }
}

/// `/dev/udmabuf`, which makes the files.
#[derive(Debug)]
pub struct Maker(File);

impl Maker {
    /// # Errors
    /// If the kernel has none, or the person may not open it.
    pub fn open() -> io::Result<Self> {
        let file = File::options()
            .read(true)
            .write(true)
            .open("/dev/udmabuf")?;
        Ok(Self(file))
    }

    /// One file of these stretches of `memory`, in their order. `memory` is
    /// a memfd that can no longer shrink, and every stretch is whole pages.
    ///
    /// # Errors
    /// If the kernel refuses them.
    pub fn make(&self, memory: BorrowedFd, stretches: &[Stretch]) -> io::Result<OwnedFd> {
        let request = Request::new(memory, stretches)?;
        // `UDMABUF_CREATE_LIST`, whose head is one word.
        let create = libc::_IOW::<u64>(u32::from(b'u'), 0x43);
        // SAFETY: the kernel reads as many items as the head says, which are
        // there until it has answered.
        let file = unsafe { libc::ioctl(self.0.as_raw_fd(), create, request.0.as_ptr()) };
        if file < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the kernel made the file for this call alone.
        Ok(unsafe { OwnedFd::from_raw_fd(file) })
    }
}

/// `struct udmabuf_create_list` with its items. Two 32 bit numbers that lie
/// side by side are one word here, the first in its lower half.
struct Request(Vec<u64>);

/// `UDMABUF_FLAGS_*`
#[repr(u32)]
enum Flag {
    CloseOnExec = 1,
}

impl Request {
    fn new(memory: BorrowedFd, stretches: &[Stretch]) -> io::Result<Self> {
        let count = u32::try_from(stretches.len()).map_err(io::Error::other)?;
        let file = u64::from(memory.as_raw_fd().cast_unsigned());
        let head = u64::from(count) << 32 | u64::from(Flag::CloseOnExec as u32);
        let items = stretches
            .iter()
            .flat_map(|stretch| [file, stretch.offset, stretch.size]);
        Ok(Self(std::iter::once(head).chain(items).collect()))
    }
}

#[cfg(test)]
mod tests;
