//! One of the system's commands, typed in the container.

use std::os::unix::net::UnixStream;
use std::process::ExitCode;

use miette::{Context, IntoDiagnostic, Result};

use crate::files::Files;
use crate::place::Place;
use crate::request::{Reply, Request, Wire};

/// Has the computer run it, in this program's place. Ended by Ctrl-C, this
/// lets go of the socket, and the computer ends what runs there.
#[derive(Debug)]
pub struct Caller<'a> {
    name: &'a str,
}

impl<'a> Caller<'a> {
    pub const fn new(name: &'a str) -> Self {
        Self { name }
    }

    pub fn run(&self, words: Vec<String>) -> Result<ExitCode> {
        let door = UnixStream::connect(Place::Door.path())
            .into_diagnostic()
            .wrap_err("the computer does not take commands from here")?;
        Files::send(&door).into_diagnostic()?;
        let folder = std::env::current_dir().unwrap_or_default();
        let request = Request::new(self.name, words, folder, std::env::vars());
        Wire::write(&door, &request)?;
        match Wire::read(&door)? {
            Reply::Ended(status) => Ok(status.into()),
            Reply::Refused(why) => {
                eprintln!("{}: {why}", self.name);
                Ok(ExitCode::from(126))
            }
        }
    }
}
