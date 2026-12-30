//! A connection to the portal bus that is the app's.

use std::io::{self, Read};
use std::net::Shutdown;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, ExitCode, Stdio};

use miette::{Context, IntoDiagnostic, Result, bail};
use rustix::process::{DumpableBehavior, set_dumpable_behavior};
use rustix::thread::{LinkNameSpaceType, move_into_link_name_space};

use crate::files::Files;

/// Flatpak's portal knows an app by the process that connected: what is in
/// `/.flatpak-info` as that process sees it. This program connects, goes
/// into the app's sandbox, and gives the connection to who asked for it.
#[derive(Debug)]
pub struct Caller {
    program: Child,
    door: UnixStream,
}

impl Caller {
    /// Connects to the bus at `path` for the program at the other end of
    /// `app`. The connection is the app's for as long as the caller lives.
    ///
    /// # Errors
    /// When the bus or that program is gone.
    pub fn connect(app: &UnixStream, path: &std::path::Path) -> io::Result<(Self, UnixStream)> {
        let peer = rustix::net::sockopt::socket_peercred(app)?.pid;
        let (door, theirs) = UnixStream::pair()?;
        let program = Command::new(std::env::current_exe()?)
            .arg("caller")
            .arg(peer.to_string())
            .arg(path)
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .stdout(Stdio::null())
            .spawn()?;
        let caller = Self { program, door };
        let mut files = Files::from(&caller.door);
        files.read_exact(&mut [0])?;
        let bus = files.received().pop();
        let bus = bus.ok_or_else(|| io::Error::other("no connection to the portal bus came"))?;
        Ok((caller, bus.into()))
    }

    /// `caller <process> <bus>`, until the other end of its input is closed.
    ///
    /// # Errors
    /// When the bus or the app is gone.
    pub fn main(arguments: &[String]) -> Result<ExitCode> {
        let [app, bus] = arguments else {
            bail!("usage: losos-app-machine caller <process> <bus>");
        };
        let bus = UnixStream::connect(bus)
            .into_diagnostic()
            .wrap_err_with(|| format!("connecting to {bus}"))?;
        let space = |name: &str| {
            std::fs::File::open(format!("/proc/{app}/ns/{name}"))
                .into_diagnostic()
                .wrap_err("finding the app")
        };
        // Its files first: among its users, this could not reach them.
        let (files, users) = (space("mnt")?, space("user")?);
        for (space, kind) in [
            (files, LinkNameSpaceType::Mount),
            (users, LinkNameSpaceType::User),
        ] {
            move_into_link_name_space(space.as_fd(), Some(kind))
                .into_diagnostic()
                .wrap_err("going into the app's sandbox")?;
        }
        // Else only root could look at where this is.
        set_dumpable_behavior(DumpableBehavior::Dumpable).into_diagnostic()?;
        let door = std::io::stdin().as_fd().try_clone_to_owned();
        let mut door = UnixStream::from(door.into_diagnostic()?);
        Files::send(&door, &[0], &[bus]).into_diagnostic()?;
        let _ = door.read(&mut [0]);
        Ok(ExitCode::SUCCESS)
    }
}

impl Drop for Caller {
    fn drop(&mut self) {
        let _ = self.door.shutdown(Shutdown::Both);
        let _ = self.program.wait();
    }
}
