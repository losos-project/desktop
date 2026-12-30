use std::io;
use std::os::fd::{AsRawFd, OwnedFd};

/// A program's memory, as the file that the renderer and the card have it by.
#[derive(Debug)]
pub struct Shared {
    program: u32,
    /// Ours, by which we see who else has it.
    file: OwnedFd,
    /// The program is done with it.
    freed: bool,
}

impl Shared {
    pub const fn new(program: u32, file: OwnedFd) -> Self {
        Self {
            program,
            file,
            freed: false,
        }
    }

    pub const fn program(&self) -> u32 {
        self.program
    }

    pub const fn freed(&self) -> bool {
        self.freed
    }

    /// `program` is done with it. False if it was so before, or if the
    /// memory is another's.
    pub const fn free(&mut self, program: u32) -> bool {
        let frees = self.program == program && !self.freed;
        self.freed |= frees;
        frees
    }

    /// Whether only we have it, so that Windows may use the memory for
    /// something else: neither a process of the renderer's nor the card
    /// will write to it again.
    pub fn alone(&self) -> io::Result<bool> {
        let path = format!("/proc/self/fdinfo/{}", self.file.as_raw_fd());
        Ok(Self::count(&std::fs::read_to_string(path)?) == Some(1))
    }

    /// The kernel's count of those who have a dma-buf.
    fn count(info: &str) -> Option<u64> {
        info.lines()
            .find_map(|line| line.strip_prefix("count:"))?
            .trim()
            .parse()
            .ok()
    }
}

#[cfg(test)]
mod tests;
