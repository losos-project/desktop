//! The machine's half calling back: the host listens, has the guest agent
//! start it, and takes the connection that comes from the machine and knows
//! the token.

use std::io;
use std::time::{Duration, Instant};

use miette::{IntoDiagnostic, WrapErr, bail};
use vsock::{VMADDR_CID_ANY, VsockAddr, VsockListener, VsockStream};

use crate::{Agent, Helper, Tag, Token};

/// One call to the machine, being set up.
pub struct Visit<'a> {
    pub agent: &'a Agent,
    pub helper: &'a Helper,
    pub token: &'a Token,
}

impl Visit<'_> {
    /// How long the machine's half may take to call.
    const PATIENCE: Duration = Duration::from_mins(1);
    /// Any free port, `VMADDR_PORT_ANY`.
    const ANY_PORT: u32 = u32::MAX;

    /// Starts the machine's half and waits for it to call.
    ///
    /// # Errors
    /// It does not start, or does not call.
    pub fn connect(&self) -> miette::Result<VsockStream> {
        let address = self.agent.address()?;
        let listener = VsockListener::bind(&VsockAddr::new(VMADDR_CID_ANY, Self::ANY_PORT))
            .into_diagnostic()
            .wrap_err("cannot listen for the Flatpak machine")?;
        listener.set_nonblocking(true).into_diagnostic()?;
        let port = listener.local_addr().into_diagnostic()?.port().to_string();
        let pid = self
            .agent
            .spawn(&self.helper.path, &[&port], self.token.text())?;

        let started = Instant::now();
        let mut looked = started;
        loop {
            match listener.accept() {
                Ok((link, peer)) => {
                    if peer.cid() == address.0 && self.knows_token(&link).unwrap_or(false) {
                        return Ok(link);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => return Err(error).into_diagnostic(),
            }
            if looked.elapsed() > Duration::from_secs(1) {
                looked = Instant::now();
                if let Some(ended) = self.agent.ended(pid)? {
                    bail!("the Flatpak machine could not call back: {}", ended.errors);
                }
            }
            if started.elapsed() > Self::PATIENCE {
                bail!("the Flatpak machine did not call back within a minute");
            }
        }
    }

    /// Whether whoever connected starts with the token.
    fn knows_token(&self, mut link: &VsockStream) -> io::Result<bool> {
        link.set_nonblocking(false)?;
        link.set_read_timeout(Some(Duration::from_secs(5)))?;
        let hello = Tag::receive(&mut link)?;
        link.set_read_timeout(None)?;
        Ok(hello == Some((Tag::Hello, self.token.text().as_bytes().to_vec())))
    }
}
