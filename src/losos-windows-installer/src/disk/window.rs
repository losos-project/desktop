//! One partition as a byte-addressed file.
use std::io::{self, Read, Seek, SeekFrom, Write};

use super::{AlignedBuf, Device};

/// One partition of a [`Device`] as a byte-addressed file, for the FAT
/// library. A read or write that does not cover whole sectors reads the
/// sectors around it first.
pub struct Window<'a> {
    device: &'a mut Device,
    start: u64,
    len: u64,
    pos: u64,
}

impl<'a> Window<'a> {
    pub fn new(device: &'a mut Device, start: u64, len: u64) -> Window<'a> {
        Window {
            device,
            start,
            len,
            pos: 0,
        }
    }

    /// The sector-aligned span around `n` bytes at the current position.
    fn span(&self, n: usize) -> (u64, usize) {
        let sector = self.device.sector_size();
        let first = (self.start + self.pos) / sector * sector;
        let end = (self.start + self.pos + n as u64).div_ceil(sector) * sector;
        (first, (end - first) as usize)
    }

    fn clamp(&self, n: usize) -> usize {
        n.min((self.len.saturating_sub(self.pos)) as usize)
    }
}

impl Read for Window<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.clamp(buf.len().min(1 << 20));
        if n == 0 {
            return Ok(0);
        }
        let (first, span) = self.span(n);
        let mut sectors = AlignedBuf::new(span);
        self.device.read_at(first, &mut sectors)?;
        let skip = (self.start + self.pos - first) as usize;
        buf[..n].copy_from_slice(&sectors[skip..skip + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Write for Window<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.clamp(buf.len().min(1 << 20));
        if n == 0 {
            return if buf.is_empty() {
                Ok(0)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "write past the partition's end",
                ))
            };
        }
        let (first, span) = self.span(n);
        let mut sectors = AlignedBuf::new(span);
        let skip = (self.start + self.pos - first) as usize;
        let sector = self.device.sector_size() as usize;
        // Only the first and last sector can be partly covered.
        if skip != 0 || !n.is_multiple_of(sector) {
            self.device.read_at(first, &mut sectors)?;
        }
        sectors[skip..skip + n].copy_from_slice(&buf[..n]);
        self.device.write_at(first, &sectors)?;
        self.pos += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.device.flush()
    }
}

impl Seek for Window<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let pos = match to {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::End(d) => self.len.checked_add_signed(d),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
        };
        match pos {
            Some(p) if p <= self.len => {
                self.pos = p;
                Ok(p)
            }
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek outside the partition",
            )),
        }
    }
}
