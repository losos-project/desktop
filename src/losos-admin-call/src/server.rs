//! Root's half: one call on the socket systemd handed over.

use std::{
    io::{self, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    process::{Command, Output, Stdio},
};

use losos_vm_call::{exit_code, write_frame, EXIT, MAX_FRAME, STDERR, STDOUT};
use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::info;

use crate::{caller::Caller, request::Request};

/// What the image lets an administrator run (nixos/modules/admin-call.nix).
pub struct Service {
    /// The polkit action that guards it.
    pub action: String,
    pub command: String,
    /// The first arguments it may be run with.
    pub verbs: Vec<String>,
}

impl Service {
    fn allows(&self, request: &Request) -> bool {
        request
            .args
            .first()
            .is_some_and(|verb| self.verbs.contains(verb))
    }

    fn run(&self, request: &Request) -> io::Result<Output> {
        let mut child = Command::new(&self.command)
            .args(&request.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            // A command that does not read its input has closed it.
            let _ = stdin.write_all(&request.input);
        }
        child.wait_with_output()
    }
}

/// One caller's connection.
pub struct Server(UnixStream);

impl Server {
    /// The connection on standard input, as `Accept=yes` leaves it.
    pub fn from_stdin() -> Result<Self> {
        io::stdin()
            .as_fd()
            .try_clone_to_owned()
            .map(|socket| Self(socket.into()))
            .into_diagnostic()
            .wrap_err("standard input is not a socket")
    }

    /// Asks polkit whether the caller may have `service`, and only then
    /// reads what they want and runs it.
    pub fn serve(mut self, service: &Service) -> Result<()> {
        let action = service.action.as_str();
        let caller = Caller::of(&self.0)?;
        if !caller.may(action)? {
            info!(uid = caller.uid, action, "refused");
            return self.refuse("Nothing changed: an administrator has to authenticate first.");
        }
        let request = Request::read(&mut self.0)
            .into_diagnostic()
            .wrap_err("cannot read the call")?;
        if !service.allows(&request) {
            let verbs = service.verbs.join(", ");
            return self.refuse(&format!("This runs {verbs} and nothing else."));
        }
        // The arguments but never the input, which holds keys and tokens.
        info!(uid = caller.uid, action, args = ?request.args, "running");
        let output = service
            .run(&request)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot run {}", service.command))?;
        self.answer(&output.stdout, &output.stderr, exit_code(output.status))
            .into_diagnostic()
    }

    fn refuse(&mut self, why: &str) -> Result<()> {
        self.answer(&[], format!("{why}\n").as_bytes(), 1)
            .into_diagnostic()
    }

    fn answer(&mut self, stdout: &[u8], stderr: &[u8], status: i32) -> io::Result<()> {
        for (tag, bytes) in [(STDOUT, stdout), (STDERR, stderr)] {
            for piece in bytes.chunks(MAX_FRAME as usize) {
                write_frame(&mut self.0, tag, piece)?;
            }
        }
        write_frame(&mut self.0, EXIT, &status.to_be_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(command: &str) -> Service {
        Service {
            action: String::new(),
            command: command.to_owned(),
            verbs: vec!["set".to_owned(), "off".to_owned()],
        }
    }

    fn request(args: &[&str], input: &[u8]) -> Request {
        Request {
            args: args.iter().map(ToString::to_string).collect(),
            input: input.to_vec(),
        }
    }

    #[test]
    fn only_the_verbs_the_image_names_run() {
        let vpn = service("losos-vpn");
        assert!(vpn.allows(&request(&["set", "mullvad"], b"")));
        assert!(!vpn.allows(&request(&["up", "/etc/shadow"], b"")));
        assert!(!vpn.allows(&request(&[], b"")));
    }

    #[test]
    fn a_command_gets_the_input_and_its_output_comes_back() {
        let output = service("cat").run(&request(&[], b"token")).unwrap();
        assert_eq!(output.stdout, b"token");
    }

    #[test]
    fn a_command_that_reads_nothing_still_answers() {
        let output = service("false")
            .run(&request(&[], &vec![0; 60_000]))
            .unwrap();
        assert_eq!(exit_code(output.status), 1);
    }
}
