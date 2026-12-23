//! The command as it runs: on a pseudo-terminal, or on pipes.

use std::fs::File;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::process::{Child, Command, Stdio};

use rustix::fs::{Mode, OFlags};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};

use crate::{Size, Tag};

/// A started command and this program's ends of its input and output.
pub struct Started {
    pub child: Child,
    pub input: Option<File>,
    pub outputs: Vec<(Tag, File)>,
    /// The terminal it is on, to change its size.
    pub terminal: Option<File>,
}

impl Started {
    /// Starts `command` on a new terminal of the size given.
    ///
    /// # Errors
    /// No terminal to be had, or the command does not start.
    pub fn on_terminal(mut command: Command, size: Option<Size>) -> io::Result<Started> {
        let ours = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
        grantpt(&ours)?;
        unlockpt(&ours)?;
        let name = ptsname(&ours, Vec::new())?;
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
        let theirs: OwnedFd = rustix::fs::open(&name, flags, Mode::empty())?;
        let ours = File::from(ours);
        if let Some(size) = size {
            Self::resize(&ours, size)?;
        }
        let child = command
            .stdin(Stdio::from(theirs.try_clone()?))
            .stdout(Stdio::from(theirs.try_clone()?))
            .stderr(Stdio::from(theirs))
            .spawn()?;
        Ok(Started {
            child,
            input: Some(ours.try_clone()?),
            outputs: vec![(Tag::Output, ours.try_clone()?)],
            terminal: Some(ours),
        })
    }

    /// Starts `command` on three pipes.
    ///
    /// # Errors
    /// The command does not start.
    pub fn on_pipes(mut command: Command) -> io::Result<Started> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let file = |pipe: OwnedFd| File::from(pipe);
        let output = child
            .stdout
            .take()
            .map(|pipe| (Tag::Output, file(pipe.into())));
        let errors = child
            .stderr
            .take()
            .map(|pipe| (Tag::Errors, file(pipe.into())));
        Ok(Started {
            input: child.stdin.take().map(|pipe| file(pipe.into())),
            outputs: output.into_iter().chain(errors).collect(),
            terminal: None,
            child,
        })
    }

    /// Gives the terminal a new size, which the command hears of.
    ///
    /// # Errors
    /// It is not a terminal.
    pub fn resize(terminal: impl AsFd, size: Size) -> io::Result<()> {
        let size = Winsize {
            ws_row: size.rows,
            ws_col: size.columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        Ok(tcsetwinsize(terminal, size)?)
    }
}
