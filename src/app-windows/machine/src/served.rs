//! The machine's half: lists its apps and does what the PC asks.

mod session;
mod waypipe;

use std::{io, marker::PhantomData, path::PathBuf, process::Command, thread};

use app_server_core::files::Opener;
use app_windows_protocol::AppInfo;
use vsock::{VMADDR_CID_ANY, VsockListener};

use self::session::Session;
use crate::Port;

pub use self::waypipe::Waypipe;

/// What differs between the systems.
pub trait Guest: 'static {
    /// The system's name to people.
    #[must_use]
    fn name() -> String;

    /// Every app a person could open.
    #[must_use]
    fn apps() -> Vec<AppInfo>;

    /// The app `id` as a program for `waypipe` to run, to open `file` if
    /// there is one.
    ///
    /// # Errors
    /// Why it cannot be, for the person.
    fn app(id: &str, file: Option<&str>, waypipe: &Waypipe) -> Result<Command, String>;

    /// Where a package from the PC is kept until it is installed, and what
    /// installs it. A system that installs none has nothing here.
    #[must_use]
    fn packages() -> Option<(PathBuf, Opener)> {
        None
    }
}

/// Serves a [`Guest`].
#[derive(Clone, Copy, Debug)]
pub struct Server<G>(PhantomData<G>);

impl<G: Guest> Server<G> {
    /// Serves the PC from now on.
    ///
    /// # Errors
    /// If the machine's vsock is not there, or something else has the port.
    pub fn run() -> io::Result<()> {
        let listener = VsockListener::bind_with_cid_port(VMADDR_CID_ANY, Port::Apps.number())?;
        loop {
            match listener.accept() {
                Ok((stream, peer)) => {
                    thread::spawn(move || Session::<G>::new(stream, peer).serve());
                }
                Err(why) => eprintln!("taking a connection: {why}"),
            }
        }
    }
}
