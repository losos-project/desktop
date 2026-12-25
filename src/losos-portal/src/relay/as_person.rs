//! Files read and written as the person, by this program run as them, so
//! that the kernel checks their own access.

use std::io::{self, BufRead, Read};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use super::Relay;
use crate::stream::Stream;
use crate::{receive_stream, send_stream, write_json, Person, Reply};

impl Relay {
    /// Runs a helper as the person and passes on what it prints: its
    /// first line, the kind, and then its bytes.
    pub(super) fn fetch(
        &self,
        person: &Person,
        args: &[&std::ffi::OsStr],
        stream: &mut impl Stream,
    ) -> io::Result<()> {
        let mut child = match as_person(person, args).stdout(Stdio::piped()).spawn() {
            Ok(child) => child,
            Err(e) => return write_json(stream, &Reply::failed(e)),
        };
        let mut out = io::BufReader::new(child.stdout.take().unwrap());
        let mut kind = String::new();
        out.read_line(&mut kind)?;
        let kind = kind.trim();
        if !matches!(kind, "file" | "dir") {
            let _ = child.wait();
            return write_json(stream, &Reply::failed("cannot read it"));
        }
        write_json(
            stream,
            &Reply {
                kind: Some(kind.to_owned()),
                ..Reply::ok()
            },
        )?;
        send_stream(stream, &mut out)?;
        let _ = child.wait();
        Ok(())
    }
}

/// Hands what the caller sends to the helper `args` name, as the person.
pub(super) fn store(person: &Person, args: &[&std::ffi::OsStr], stream: &mut impl Read) -> Reply {
    let child = as_person(person, args).stdin(Stdio::piped()).spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(e) => {
            let _ = receive_stream(stream, &mut io::sink());
            return Reply::failed(e);
        }
    };
    let sent = receive_stream(stream, child.stdin.as_mut().unwrap());
    // A transfer that broke off is not the file: the helper is stopped
    // before it can put what it got over the one that is there.
    if sent.is_err() {
        let _ = child.kill();
    }
    drop(child.stdin.take());
    match (sent, child.wait()) {
        (Ok(_), Ok(status)) if status.success() => Reply::ok(),
        (Err(e), _) => Reply::failed(e),
        _ => Reply::failed("cannot write it"),
    }
}

/// This program, run as `person` with nothing of root's: their uid, gid
/// and groups, and an environment of their own.
pub(crate) fn as_person(person: &Person, args: &[&std::ffi::OsStr]) -> Command {
    let mut command =
        Command::new(std::env::current_exe().unwrap_or_else(|_| "losos-portal".into()));
    command
        .args(args)
        .env_clear()
        .env("HOME", &person.home)
        .env("USER", &person.name)
        .env("XDG_RUNTIME_DIR", format!("/run/user/{}", person.uid))
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .current_dir("/");
    let (uid, gid, groups) = (person.uid, person.gid, person.groups());
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        command.pre_exec(move || {
            if libc::setgroups(groups.len(), groups.as_ptr()) != 0
                || libc::setgid(gid) != 0
                || libc::setuid(uid) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command
}
