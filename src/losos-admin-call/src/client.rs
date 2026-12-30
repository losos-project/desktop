//! The caller's half: hands a command over and passes back what it says.

use std::{
    io::{self, Write},
    os::unix::net::UnixStream,
    path::Path,
    process::ExitCode,
};

use losos_vm_call::{read_frame, EXIT, STDERR, STDOUT};
use miette::{bail, IntoDiagnostic, Result, WrapErr};

use crate::request::Request;

/// A connection to the command a name stands for.
pub struct Client(UnixStream);

impl Client {
    /// Where the image listens for each command, as `<name>.sock`
    /// (nixos/modules/admin-call.nix).
    const SOCKETS: &'static str = "/run/losos-admin-call";

    pub fn connect(name: &str) -> Result<Self> {
        let path = Path::new(Self::SOCKETS).join(format!("{name}.sock"));
        UnixStream::connect(&path)
            .map(Self)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot reach {}", path.display()))
    }

    /// Runs the command with `args` and this process's standard input, all
    /// of it, and gives its exit status.
    pub fn call(mut self, args: &[String]) -> Result<ExitCode> {
        let request = Request::new(args, io::stdin().lock())
            .into_diagnostic()
            .wrap_err("cannot take the input")?;
        // A refusal can come, and the other end hang up, before all of this
        // is sent. The refusal is what to report, so reading goes on.
        let sent = request.write(&mut self.0);
        loop {
            match (read_frame(&mut self.0).into_diagnostic()?, &sent) {
                (Some((STDOUT, piece)), _) => {
                    io::stdout().write_all(&piece).into_diagnostic()?;
                }
                (Some((STDERR, piece)), _) => {
                    io::stderr().write_all(&piece).into_diagnostic()?;
                }
                (Some((EXIT, status)), _) => return Ok(Self::exit_code(&status)),
                (_, Err(error)) => {
                    bail!("cannot send the call: {error}");
                }
                (_, Ok(())) => {
                    bail!("the service hung up before the command finished");
                }
            }
        }
    }

    /// The exit code an [`EXIT`] frame carries, failure where it has none.
    fn exit_code(status: &[u8]) -> ExitCode {
        <[u8; 4]>::try_from(status)
            .ok()
            .and_then(|bytes| u8::try_from(i32::from_be_bytes(bytes)).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exit_status_comes_back() {
        assert_eq!(Client::exit_code(&3i32.to_be_bytes()), ExitCode::from(3));
        assert_eq!(Client::exit_code(&(-1i32).to_be_bytes()), ExitCode::FAILURE);
        assert_eq!(Client::exit_code(b""), ExitCode::FAILURE);
    }
}
