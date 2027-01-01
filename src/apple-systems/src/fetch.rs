//! Downloading a system from Apple: only the files of its archive that are
//! needed, going on where an earlier download stopped.

use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write as _},
    path::{Path, PathBuf},
};

use flate2::read::DeflateDecoder;
use losos_words::t;

use crate::{
    archive::{Archive, Entry},
    firmware::{Firmware, Member},
    range::Remote,
};

/// A download into a folder.
pub struct Fetch<'a> {
    firmware: Firmware,
    folder: &'a Path,
}

/// What is written, with its size and checksum.
struct Checked<W> {
    out: W,
    size: u64,
    checksum: crc32fast::Hasher,
}

impl<'a> Fetch<'a> {
    pub const fn new(firmware: Firmware, folder: &'a Path) -> Self {
        Self { firmware, folder }
    }

    /// Downloads what is not here yet, and checks it.
    pub fn run(&self) -> Result<(), String> {
        fs::create_dir_all(self.folder).map_err(|error| error.to_string())?;
        let remote = Remote::at(self.firmware.url());
        let missing = |member: &&Member| !self.folder.join(member.file_name()).exists();
        if self.firmware.members().iter().find(missing).is_none() {
            return Ok(());
        }
        if !self.firmware.is_archive() {
            return self.whole(remote);
        }
        let archive = Archive::open(remote)?;
        for &member in self.firmware.members().iter().filter(missing) {
            let entry = archive.find(member)?;
            let part = self.part(remote, member, entry.start())?;
            self.finish(member, entry, &part)?;
        }
        Ok(())
    }

    /// Downloads an update, whose one file has no checksum beside it: each
    /// of its blocks is signed, and `fwprep` checks them as it reads them.
    fn whole(&self, remote: Remote) -> Result<(), String> {
        self.firmware.members().iter().try_for_each(|&member| {
            let part = self.part(remote, member, 0)?;
            fs::rename(part, self.folder.join(member.file_name()))
                .map_err(|error| error.to_string())
        })
    }

    /// The bytes of `member`, from `start` on, in a file of their own.
    fn part(&self, remote: Remote, member: Member, start: u64) -> Result<PathBuf, String> {
        let part = self.folder.join(format!("{}.part", member.file_name()));
        let length = member.packed();
        if part.metadata().is_ok_and(|part| part.len() > length) {
            fs::remove_file(&part).map_err(|error| error.to_string())?;
        }
        remote.save(start, length, &part)?;
        Ok(part)
    }

    /// Checks a file that is here in full, and gives it its name.
    fn finish(&self, member: Member, entry: Entry, part: &Path) -> Result<(), String> {
        let whole = self.folder.join(member.file_name());
        let checked = if entry.is_compressed() {
            let new = whole.with_extension("new");
            let checked = Self::inflate(part, &new);
            checked.map(|is| (is, new))
        } else {
            Self::check(part).map(|is| (is, part.to_owned()))
        };
        let (is, ready) = checked.map_err(|error| error.to_string())?;
        if is != entry.whole() {
            // It would be found complete again, and be as wrong.
            let _ = fs::remove_file(part);
            return Err(t!(
                "%{file} did not arrive as Apple sent it. Trying again downloads it again.",
                file = member.file_name()
            ));
        }
        fs::rename(&ready, &whole).map_err(|error| error.to_string())?;
        // Gone already when it was the file itself.
        let _ = fs::remove_file(part);
        Ok(())
    }

    fn inflate(part: &Path, to: &Path) -> io::Result<(u64, u32)> {
        let packed = DeflateDecoder::new(BufReader::new(File::open(part)?));
        Checked::copy(packed, BufWriter::new(File::create(to)?))
    }

    fn check(part: &Path) -> io::Result<(u64, u32)> {
        Checked::copy(File::open(part)?, io::sink())
    }
}

impl<W: io::Write> Checked<W> {
    fn copy(mut from: impl Read, out: W) -> io::Result<(u64, u32)> {
        let mut to = Self {
            out,
            size: 0,
            checksum: crc32fast::Hasher::new(),
        };
        let mut buffer = vec![0; 1 << 20];
        loop {
            let length = from.read(&mut buffer)?;
            if length == 0 {
                to.flush()?;
                return Ok((to.size, to.checksum.finalize()));
            }
            to.write_all(&buffer[..length])?;
        }
    }
}

impl<W: io::Write> io::Write for Checked<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let length = self.out.write(bytes)?;
        self.checksum.update(&bytes[..length]);
        self.size += length as u64;
        Ok(length)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

#[cfg(test)]
mod tests;
