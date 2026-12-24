//! Root's end of the tools channel, which every person's machine connects to.
//!
//! Root listens, since a port any account could listen on would let one
//! answer another's machine. It reads nothing the machine sends: it learns
//! whose machine it is from the address the kernel stamps on the connection,
//! becomes that person, and only then passes the request on, to a socket in
//! their runtime folder.

use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::time::Duration;

use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use tracing::warn;
use vsock::VsockStream;

use losos_agent_machine::{reply, Person};

use crate::read_line;
use crate::tools::Session;

/// One connection from a machine, which systemd hands over as stdin.
pub struct Delivery {
    machine: VsockStream,
}

impl Delivery {
    pub fn from_stdin() -> Result<Self> {
        let stdin = std::io::stdin().as_fd().try_clone_to_owned();
        Ok(Self {
            machine: stdin.into_diagnostic()?.into(),
        })
    }

    /// As root: carries on as the person whose machine it is, so whatever
    /// they put in their runtime folder leads no further than they can go
    /// themselves.
    pub fn start(&self) -> Result<()> {
        let peer = self.machine.peer_addr().into_diagnostic()?.cid();
        let person = Person::with_machine(peer)
            .ok_or_else(|| miette!("refused: {peer} is no person's Agent machine"))?;
        let runtime = person.runtime();
        let folder = std::fs::symlink_metadata(&runtime)
            .into_diagnostic()
            .wrap_err_with(|| format!("uid {} is not signed in", person.uid))?;
        if folder.uid() != person.uid {
            bail!("{} is not uid {}'s", runtime.display(), person.uid);
        }
        let itself = std::env::current_exe().into_diagnostic()?;
        let error = Command::new(itself)
            .arg("carry")
            .env("XDG_RUNTIME_DIR", runtime)
            .uid(person.uid)
            .gid(folder.gid())
            .exec();
        Err(error)
            .into_diagnostic()
            .wrap_err("cannot carry on as the person")
    }

    /// As the person: their machine's one request to their session, and the
    /// answer back, or why there is none.
    pub fn carry(mut self) -> Result<()> {
        self.machine
            .set_read_timeout(Some(Duration::from_secs(30)))
            .into_diagnostic()?;
        let line = read_line(&mut self.machine)?;
        let answer = Session::from_environment()
            .and_then(|session| session.ask(&line))
            .unwrap_or_else(|error| {
                warn!("{error:?}");
                reply(Err(error.to_string()))
            });
        writeln!(self.machine, "{answer}").into_diagnostic()
    }
}
