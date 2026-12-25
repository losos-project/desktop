//! Writing into partitions of a whole disk.
//!
//! Windows lets a program write a physical disk's sectors only in whole,
//! aligned sectors, and only outside any mounted filesystem. Every partition
//! this program writes is one it has just created, of a type Windows mounts
//! nothing from, so the second rule holds by construction; the first is
//! [`Device`]'s contract, and [`Window`] is the one place that turns
//! byte-sized reads and writes (a FAT filesystem's) into sector ones.
//!
//! The same code runs on Linux over a disk image file, which is how the
//! tests and the QEMU check in docs/windows-installer.md exercise it.
use std::fs::File;
use std::io;

mod aligned;
mod window;
mod xz;

pub use aligned::AlignedBuf;
pub use window::Window;
pub use xz::write_xz;

/// A disk opened as a file, read and written in whole sectors:
/// `\\.\PhysicalDriveN` on Windows, an image on Linux.
pub struct Device {
    file: File,
    sector: u64,
}

impl Device {
    #[must_use]
    pub fn new(file: File, sector: u64) -> Device {
        Device { file, sector }
    }

    fn check(&self, offset: u64, len: usize) -> io::Result<()> {
        if !offset.is_multiple_of(self.sector) || !(len as u64).is_multiple_of(self.sector) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "unaligned disk access: {len} bytes at {offset} on {}-byte sectors",
                    self.sector
                ),
            ));
        }
        Ok(())
    }

    #[must_use]
    pub fn sector_size(&self) -> u64 {
        self.sector
    }

    /// Fills `buf` from the disk at `offset`.
    ///
    /// # Errors
    /// When the access is not whole sectors, or the disk fails or ends.
    pub fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.check(offset, buf.len())?;
        #[cfg(unix)]
        {
            std::os::unix::fs::FileExt::read_exact_at(&self.file, buf, offset)
        }
        #[cfg(windows)]
        {
            let mut done = 0;
            while done < buf.len() {
                let n = std::os::windows::fs::FileExt::seek_read(
                    &self.file,
                    &mut buf[done..],
                    offset + done as u64,
                )?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                done += n;
            }
            Ok(())
        }
    }

    /// Writes `buf` to the disk at `offset`.
    ///
    /// # Errors
    /// When the access is not whole sectors, or the disk fails or is full.
    pub fn write_at(&mut self, offset: u64, buf: &[u8]) -> io::Result<()> {
        self.check(offset, buf.len())?;
        #[cfg(unix)]
        {
            std::os::unix::fs::FileExt::write_all_at(&self.file, buf, offset)
        }
        #[cfg(windows)]
        {
            let mut done = 0;
            while done < buf.len() {
                let n = std::os::windows::fs::FileExt::seek_write(
                    &self.file,
                    &buf[done..],
                    offset + done as u64,
                )?;
                if n == 0 {
                    return Err(io::ErrorKind::WriteZero.into());
                }
                done += n;
            }
            Ok(())
        }
    }

    /// Waits until everything written is on the disk.
    ///
    /// # Errors
    /// When the disk fails.
    pub fn flush(&mut self) -> io::Result<()> {
        self.file.sync_all()
    }
}
