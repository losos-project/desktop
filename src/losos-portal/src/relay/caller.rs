//! Who is asking, and whether they may be heard.

use std::io;
use std::os::unix::net::UnixStream;
use std::process::Command;

use losos_machines::Machine;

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

pub(super) fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = libc::socklen_t::try_from(size_of::<libc::ucred>()).map_err(io::Error::other)?;
    // SAFETY: cred and len are valid for writes of the sizes given.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &raw mut len,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(cred.uid)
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
