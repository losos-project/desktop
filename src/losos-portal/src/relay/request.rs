//! One request, answered for whoever made it.

use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tracing::{info, warn};

use super::as_person::{as_person, store};
use super::caller::{active_person, Bound, Caller};
use super::Relay;
use crate::picture::Picture;
use crate::stream::Stream;
use crate::{expect_frame, read_json, receive_stream, safe_name, write_json, Body, Reply, Request};

impl Relay {
    pub(super) fn one(
        &self,
        caller: &Caller,
        bound: &Bound,
        mut stream: impl Stream,
    ) -> io::Result<()> {
        // A request that does not come is not waited for, and one that
        // comes is the business of whoever the connection was let in for.
        stream.wait_at_most(Some(Duration::from_secs(30)));
        let request: Request = read_json(&mut stream)?;
        // A call's body is a part of the request, and comes with it.
        if !matches!(request, Request::Call { .. }) {
            stream.wait_at_most(None);
        }
        let person = match active_person() {
            Some(person) if bound.holds(&person) => person,
            Some(_) => {
                return write_json(
                    &mut stream,
                    &Reply::failed("the person in front has changed"),
                );
            }
            None => {
                return write_json(&mut stream, &Reply::failed("nobody is signed in"));
            }
        };
        match (caller, request) {
            (
                Caller::Host | Caller::Machine(_),
                Request::Call {
                    interface,
                    method,
                    signature,
                    ..
                },
            ) => {
                let body = Body {
                    signature,
                    bytes: expect_frame(&mut stream)?,
                };
                stream.wait_at_most(None);
                self.call(caller, &person, &interface, &method, &body, stream)
            }
            (Caller::Machine(machine), Request::Fetch { path }) => {
                let (holder, path) = (person.holds(machine), PathBuf::from(path));
                if !self.grants.allowed(holder, &path, |a| a.read) {
                    warn!(machine = %machine.name, path = %path.display(), "fetch refused");
                    return write_json(
                        &mut stream,
                        &Reply::failed("not a file picked for this machine"),
                    );
                }
                Self::fetch(&person, &["read".as_ref(), path.as_os_str()], &mut stream)
            }
            (Caller::Machine(machine), Request::Store { path }) => {
                let (holder, path) = (person.holds(machine), PathBuf::from(path));
                if !self.grants.allowed(holder, &path, |a| a.write) {
                    warn!(machine = %machine.name, path = %path.display(), "store refused");
                    // Read and drop what was sent, so the caller hears why.
                    receive_stream(&mut stream, &mut io::sink())?;
                    return write_json(
                        &mut stream,
                        &Reply::failed("not a file picked for this machine to write"),
                    );
                }
                info!(machine = %machine.name, path = %path.display(), "written back");
                let reply = store(&person, &["write".as_ref(), path.as_os_str()], &mut stream);
                write_json(&mut stream, &reply)
            }
            (Caller::Machine(machine), Request::Remove { path }) => {
                let (holder, path) = (person.holds(machine), PathBuf::from(path));
                // Only under a folder picked for it, never the folder
                // itself or a file picked alone.
                if !self.grants.under_tree(holder, &path, |a| a.write) {
                    warn!(machine = %machine.name, path = %path.display(), "remove refused");
                    return write_json(
                        &mut stream,
                        &Reply::failed("not in a folder picked for this machine"),
                    );
                }
                info!(machine = %machine.name, path = %path.display(), "removed");
                let removed = as_person(&person, &["remove".as_ref(), path.as_os_str()])
                    .stdin(Stdio::null())
                    .status();
                let reply = match removed {
                    Ok(status) if status.success() => Reply::ok(),
                    _ => Reply::failed(format!("cannot remove {}", path.display())),
                };
                write_json(&mut stream, &reply)
            }
            (Caller::Machine(machine), Request::Upload { name }) => {
                let name = safe_name(&name);
                let mut reply = store(
                    &person,
                    &["upload".as_ref(), machine.name.as_ref(), name.as_ref()],
                    &mut stream,
                );
                if reply.ok {
                    let path = Picture::uploads(&person.home, &machine.name).join(name);
                    reply.path = Some(path.to_string_lossy().into_owned());
                }
                write_json(&mut stream, &reply)
            }
            (Caller::Portal, Request::Screenshot) => {
                Self::fetch(&person, &["screenshot".as_ref()], &mut stream)
            }
            (Caller::Portal, Request::Question) => Self::question(&person, &stream),
            (caller, request) => {
                warn!(caller = caller.name(), ?request, "refused");
                write_json(&mut stream, &Reply::failed("not allowed from here"))
            }
        }
    }
}
