//! Who is asking, and whether they may be heard.

use std::io;
use std::os::unix::net::UnixStream;
use std::process::Command;

use losos_machines::Machine;
use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};

use crate::grants::Holder;
use crate::Person;

/// Who is asking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Caller {
    /// An app on the host, run by the person in front.
    Host,
    /// A machine.
    Machine(Machine),
    /// The portal machine itself, for the screen.
    Portal,
}

impl Caller {
    pub(super) fn name(&self) -> &str {
        match self {
            Caller::Host => "host",
            Caller::Machine(machine) => &machine.name,
            Caller::Portal => "portal",
        }
    }
}

/// Whom a connection was let in for. The person in front may change
/// while it waits to be read, and then it is no one's to serve.
pub(super) enum Bound {
    /// The person with this uid, for a host process.
    Uid(u32),
    /// The person a machine was made for.
    Owner(String),
    /// A machine that belongs to no one in particular.
    Anyone,
}

impl Bound {
    pub(super) fn holds(&self, person: &Person) -> bool {
        match self {
            Bound::Uid(uid) => person.uid == *uid,
            Bound::Owner(name) => &person.name == name,
            Bound::Anyone => true,
        }
    }
}

/// The person whose session is in front, on seat0.
#[must_use]
pub fn active_person() -> Option<Person> {
    let output = |args: &[&str]| -> Option<String> {
        let out = Command::new("loginctl").args(args).output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
        (out.status.success() && !text.is_empty()).then_some(text)
    };
    let session = output(&["show-seat", "seat0", "-p", "ActiveSession", "--value"])?;
    let name = output(&["show-session", &session, "-p", "Name", "--value"])?;
    Person::named(&name)
}

/// The uid of the process at the other end of `stream`.
pub(super) fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    Ok(getsockopt(stream, PeerCredentials)?.uid())
}

impl Person {
    /// This person's side of a grant to `machine`.
    pub(super) fn holds<'a>(&self, machine: &'a Machine) -> Holder<'a> {
        Holder {
            person: self.uid,
            machine: &machine.uuid,
        }
    }
}
