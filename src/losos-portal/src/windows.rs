//! `losos-portal windows` and `window`: a machine's windows on their way to
//! the desktop of whoever they are for (docs/hypervisor.md, "A machine's
//! windows").
//!
//! systemd holds the port every machine's windows come in at, so no account
//! can take it, and starts this for each connection, as its stdin. Root
//! learns which machine it is from the address the kernel stamps on it,
//! reads nothing it sends, and becomes the person before going near their
//! runtime folder, where their desktop has a waypipe client for the machine.

use std::io;
use std::net::Shutdown;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use losos_machines::{Machine, Machines};
use miette::{miette, Context, IntoDiagnostic, Result};
use vsock::VsockStream;

use crate::relay::{active_person, as_person};
use crate::Person;

/// A connection that brings a window, or more of one app's.
pub struct Window {
    guest: OwnedFd,
}

impl Window {
    /// How long the desktop may take to see that the machine runs, and start
    /// its waypipe client.
    const CLIENT: Duration = Duration::from_secs(5);

    /// The connection systemd hands over as stdin.
    ///
    /// # Errors
    /// If stdin is closed or cannot be copied.
    pub fn from_stdin() -> Result<Window> {
        let guest = io::stdin().as_fd().try_clone_to_owned().into_diagnostic()?;
        Ok(Window { guest })
    }

    /// As root: carries on as the person the window is for.
    ///
    /// # Errors
    /// If no machine has its address, or nobody the machine is for is signed in.
    pub fn route(self) -> Result<()> {
        let peer = VsockStream::from(self.guest).peer_addr();
        let cid = peer.into_diagnostic()?.cid();
        let machine = Machines::look()
            .and_then(|machines| machines.at(cid))
            .into_diagnostic()
            .wrap_err_with(|| format!("refused: cannot tell which machine has address {cid}"))?
            .ok_or_else(|| miette!("refused: no machine has address {cid}"))?;
        let person = Self::person(&machine, Person::named, active_person)
            .ok_or_else(|| miette!("refused: {} is for nobody signed in", machine.name))?;
        let error = as_person(&person, &["window".as_ref(), machine.name.as_ref()]).exec();
        Err(error)
            .into_diagnostic()
            .wrap_err("cannot carry on as the person")
    }

    /// Whose desktop shows `machine`: the person's it was made for, or that
    /// of the person in front when it is nobody's.
    fn person(
        machine: &Machine,
        named: impl Fn(&str) -> Option<Person>,
        front: impl Fn() -> Option<Person>,
    ) -> Option<Person> {
        match &machine.person {
            Some(owner) => named(owner),
            None => front(),
        }
    }

    /// As the person: joins the connection to their desktop's waypipe client
    /// for `machine`, until both ends have closed.
    ///
    /// # Errors
    /// If their desktop has no such client, or the connection breaks off.
    pub fn carry(self, machine: &str) -> Result<()> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .ok_or_else(|| miette!("XDG_RUNTIME_DIR is not set"))?;
        let client = runtime.join(format!("derisk/machines/{machine}.waypipe"));
        let desktop = Self::reach(&client, Self::CLIENT)
            .into_diagnostic()
            .wrap_err_with(|| format!("no desktop at {}", client.display()))?;
        self.join(&desktop).into_diagnostic()
    }

    fn reach(client: &Path, wait: Duration) -> io::Result<UnixStream> {
        let deadline = Instant::now() + wait;
        loop {
            match UnixStream::connect(client) {
                Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
                reached => return reached,
            }
        }
    }

    fn join(self, desktop: &UnixStream) -> io::Result<()> {
        // A vsock stream, which is read, written and closed as a Unix one is.
        let guest = UnixStream::from(self.guest);
        thread::scope(|scope| {
            let there = scope.spawn(|| Self::copy(&guest, desktop));
            let back = Self::copy(desktop, &guest);
            let there = there
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("the copying thread panicked")));
            back.and(there)
        })
    }

    /// Copies until `from` ends, and tells `to` that no more is coming.
    fn copy(mut from: &UnixStream, mut to: &UnixStream) -> io::Result<()> {
        let copied = io::copy(&mut from, &mut to);
        let _ = to.shutdown(Shutdown::Write);
        copied.map(drop)
    }
}

#[cfg(test)]
#[path = "windows/tests.rs"]
mod tests;
