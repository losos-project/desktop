use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use rustix::net::sockopt::socket_peercred;
use windows_card_protocol::{Cookie, Page, Place};
use windows_card_shared_memory::Stretch;

/// All of Windows' memory: the file that QEMU keeps it in.
#[derive(Debug)]
pub struct Memory(File);

impl Memory {
    /// The memory of the machine whose QEMU listens at the other end.
    ///
    /// # Errors
    /// If QEMU is not ours to look at, or keeps the memory in no such file.
    pub fn behind(port: &UnixStream) -> io::Result<Self> {
        let qemu = socket_peercred(port)?.pid.as_raw_nonzero();
        let files = PathBuf::from(format!("/proc/{qemu}/fd"));
        for entry in std::fs::read_dir(files)? {
            let path = entry?.path();
            if path.read_link().is_ok_and(|name| Self::is(&name)) {
                let file = File::options().read(true).write(true).open(path)?;
                return Ok(Self(file));
            }
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "QEMU keeps Windows' memory in no memfd",
        ))
    }

    /// What `-object memory-backend-memfd` names its file.
    fn is(name: &Path) -> bool {
        name.to_string_lossy()
            .starts_with("/memfd:memory-backend-memfd")
    }

    /// Where the pages lie that start with these cookies, in their order.
    /// Cookies are random, so no other page starts with one.
    ///
    /// # Errors
    /// If the memory cannot be read.
    pub fn find(&self, cookies: &[Cookie]) -> io::Result<Option<Pages>> {
        let wanted: HashMap<&Cookie, usize> = cookies.iter().zip(0..).collect();
        let mut found = vec![None; cookies.len()];
        let mut missing = found.len();
        let end = self.0.metadata()?.len();
        let mut start = Cookie::default();
        let mut pages = (0..end / Page::Large.bytes()).map(|page| page * Page::Large.bytes());
        while missing > 0
            && let Some(page) = pages.next()
        {
            self.0.read_exact_at(&mut start, page)?;
            if let Some(&number) = wanted.get(&start) {
                missing -= usize::from(found[number].replace(page).is_none());
            }
        }
        Ok(found.into_iter().collect::<Option<_>>().map(Pages))
    }

    pub fn file(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

/// Where the large pages of a section lie in Windows' memory.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pages(Vec<u64>);

impl Pages {
    /// The stretches that `place` covers, whose size is rounded up to small
    /// pages. None if it is not all in the section.
    pub fn stretches(&self, place: Place) -> Option<Vec<Stretch>> {
        let small = 4096;
        let end = place.offset().checked_add(place.size())?;
        let end = end.checked_next_multiple_of(small)?;
        if place.size() == 0 || !place.offset().is_multiple_of(small) {
            return None;
        }
        let mut stretches: Vec<Stretch> = Vec::new();
        let mut at = place.offset();
        while at < end {
            let within = at % Page::Large.bytes();
            let page = usize::try_from(at / Page::Large.bytes()).ok()?;
            let offset = self.0.get(page)? + within;
            let size = (Page::Large.bytes() - within).min(end - at);
            let next = Stretch::new(offset, size);
            if !stretches.last_mut().is_some_and(|last| last.join(next)) {
                stretches.push(next);
            }
            at += size;
        }
        Some(stretches)
    }
}

#[cfg(test)]
mod tests;
