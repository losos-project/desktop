//! Sending what an app changed in its copies back to the host.

use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;

use nix::poll::PollTimeout;
use tracing::{info, warn};

use super::watch::Change;
use super::{Copy, Staging};
use crate::files::open_plain;
use crate::{read_json, send_stream, write_json, Reply, Request};

impl Staging {
    /// Writes each copy back to the host after the app saved it, and
    /// removes what it removed from a folder's copy, for as long as the
    /// program runs.
    pub fn write_back<S: Read + Write>(&self, connect: impl Fn() -> io::Result<S>) {
        loop {
            // One change for each host path, the last one asked for, in
            // the order the paths came: a file saved through a temporary
            // one is the file stored, and the temporary one removed, or
            // nothing when it never reached the host.
            let mut changed: Vec<Change> = Vec::new();
            // The first event, then whatever comes within a moment of it:
            // an app saving often writes, renames and writes again.
            let mut wait = PollTimeout::NONE;
            while let Some(changes) = self.next_changes(wait) {
                for change in changes {
                    let host = match &change {
                        Change::Store(copy) => copy.host.clone(),
                        Change::Remove(host) => host.clone(),
                    };
                    let same = |c: &Change| match c {
                        Change::Store(copy) => copy.host == host,
                        Change::Remove(h) => *h == host,
                    };
                    match changed.iter_mut().find(|c| same(c)) {
                        Some(earlier) => *earlier = change,
                        None => changed.push(change),
                    }
                }
                wait = 300u16.into();
            }
            for change in changed {
                match change {
                    // Gone again before it could go back; its removal, if
                    // it had reached the host, is a change of its own.
                    Change::Store(copy) if !copy.local.is_file() => {}
                    Change::Store(copy) => match store(&copy, &connect) {
                        Ok(()) => info!(host = %copy.host.display(), "written back"),
                        Err(e) => {
                            warn!(host = %copy.host.display(), error = %e, "not written back");
                        }
                    },
                    Change::Remove(host) => match remove_on_host(&host, &connect) {
                        Ok(()) => info!(host = %host.display(), "removed"),
                        Err(e) => warn!(host = %host.display(), error = %e, "not removed"),
                    },
                }
            }
            if wait.is_none() {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

fn store<S: Read + Write>(copy: &Copy, connect: impl Fn() -> io::Result<S>) -> io::Result<()> {
    let mut file = open_plain(&copy.local)?;
    // A name that is not text would be sent as another one: refused.
    let host = copy
        .host
        .to_str()
        .ok_or_else(|| io::Error::other("a name that is not text"))?;
    let mut relay = connect()?;
    write_json(
        &mut relay,
        &Request::Store {
            path: host.to_owned(),
        },
    )?;
    send_stream(&mut relay, &mut file)?;
    let reply: Reply = read_json(&mut relay)?;
    if reply.ok {
        Ok(())
    } else {
        Err(io::Error::other(reply.message.unwrap_or_default()))
    }
}

fn remove_on_host<S: Read + Write>(
    host: &Path,
    connect: impl Fn() -> io::Result<S>,
) -> io::Result<()> {
    let host = host
        .to_str()
        .ok_or_else(|| io::Error::other("a name that is not text"))?;
    let mut relay = connect()?;
    write_json(
        &mut relay,
        &Request::Remove {
            path: host.to_owned(),
        },
    )?;
    let reply: Reply = read_json(&mut relay)?;
    if reply.ok {
        Ok(())
    } else {
        Err(io::Error::other(reply.message.unwrap_or_default()))
    }
}
