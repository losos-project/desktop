use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use miette::{IntoDiagnostic, Result};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use windows_card_protocol::{Frames, FromPc, Limit, Message, ToPc};

use crate::programs::Programs;

/// The serial port to windows-card-server, and what it was used for.
#[derive(Debug)]
pub struct Session {
    port: UnixStream,
    frames: Frames<ToPc>,
    programs: Programs,
}

impl Session {
    pub const fn new(port: UnixStream, programs: Programs) -> Self {
        Self {
            port,
            frames: Frames::new(Limit::Pc),
            programs,
        }
    }

    /// Serves Windows until QEMU ends.
    ///
    /// # Errors
    /// If windows-card-server says what is no message, or QEMU is gone in the
    /// middle of one.
    pub fn serve(mut self) -> Result<()> {
        self.say(&[FromPc::Hello { number: 0 }])?;
        let mut bytes = vec![0; 1 << 16];
        loop {
            if self.wait()? {
                let size = self.port.read(&mut bytes).into_diagnostic()?;
                if size == 0 {
                    return Ok(());
                }
                self.frames.add(&bytes[..size]);
                let mut answers = Vec::new();
                while let Some(message) = self.frames.take().into_diagnostic()? {
                    self.programs.take(message, &mut answers)?;
                }
                self.say(&answers)?;
            }
            let done = self.programs.done();
            self.say(&done)?;
        }
    }

    fn say(&mut self, messages: &[FromPc]) -> Result<()> {
        let bytes: Vec<u8> = messages.iter().flat_map(Message::encode).collect();
        self.port.write_all(&bytes).into_diagnostic()
    }

    /// Waits for Windows or the renderer. True if Windows said something.
    fn wait(&self) -> Result<bool> {
        let renderer = self.programs.renderer();
        let bells: Vec<_> = self
            .programs
            .open()
            .iter()
            .filter_map(|&program| renderer.bell(program))
            .collect();
        let mut files: Vec<_> = std::iter::once(PollFd::new(&self.port, PollFlags::IN))
            .chain(bells.iter().map(|bell| PollFd::new(bell, PollFlags::IN)))
            .collect();
        let time = Self::patience(self.programs.freeing(), bells.is_empty());
        let time = time.map(Timespec::try_from).transpose().into_diagnostic()?;
        match poll(&mut files, time.as_ref()) {
            Ok(_) => Ok(!files[0].revents().is_empty()),
            Err(rustix::io::Errno::INTR) => Ok(false),
            Err(error) => Err(error).into_diagnostic(),
        }
    }

    /// Nothing tells when the card lets go of memory, or when a program's
    /// process ends in the middle of its commands, so both are looked at.
    const fn patience(freeing: bool, no_programs: bool) -> Option<Duration> {
        match (freeing, no_programs) {
            (true, _) => Some(Duration::from_millis(20)),
            (false, false) => Some(Duration::from_millis(500)),
            (false, true) => None,
        }
    }
}
