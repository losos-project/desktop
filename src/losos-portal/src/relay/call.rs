//! A portal call, passed on to the portal machine and its answer back.

use std::io;
use std::thread;

use tracing::warn;

use super::caller::Caller;
use super::portal::Busy;
use super::Relay;
use crate::stream::Stream;
use crate::{
    expect_frame, read_frame, read_json, write_frame, write_json, Body, Person, Reply, Request,
    CLOSE,
};

impl Relay {
    pub(super) fn call(
        &self,
        caller: &Caller,
        person: &Person,
        interface: &str,
        method: &str,
        body: &Body,
        mut stream: impl Stream,
    ) -> io::Result<()> {
        let _busy = Busy::new(self);
        let mut portal = match self.portal(person) {
            Ok(portal) => portal,
            Err(e) => {
                warn!(error = %e, "the portal machine is not answering");
                return write_json(
                    &mut stream,
                    &Reply::failed(format!("the portal machine is not answering: {e}")),
                );
            }
        };
        write_json(
            &mut portal,
            &Request::Call {
                interface: interface.to_owned(),
                method: method.to_owned(),
                signature: body.signature.clone(),
                caller: match caller {
                    Caller::Machine(machine) => Some(machine.name.clone()),
                    _ => None,
                },
            },
        )?;
        write_frame(&mut portal, &body.bytes)?;

        self.answer(caller, person, interface, portal, &mut stream)
    }

    /// Passes the portal machine's answer on to the caller, and ends both
    /// connections.
    pub(super) fn answer<S: Stream, P: Stream>(
        &self,
        caller: &Caller,
        person: &Person,
        interface: &str,
        mut portal: P,
        stream: &mut S,
    ) -> io::Result<()> {
        // The caller withdraws the request with `close`, or by going away.
        let mut from_caller = stream.try_clone()?;
        let mut to_portal = portal.try_clone()?;
        thread::spawn(move || {
            let frame = read_frame(&mut from_caller);
            if !matches!(frame, Ok(Some(ref f)) if f != CLOSE) {
                let _ = write_frame(&mut to_portal, CLOSE);
            }
        });
        let answered = self.pass_on(caller, person, interface, &mut portal, stream);
        // Ends the thread that waits for the caller to withdraw as well,
        // which would hold both connections for as long as the caller likes.
        stream.shutdown();
        portal.shutdown();
        answered
    }

    fn pass_on(
        &self,
        caller: &Caller,
        person: &Person,
        interface: &str,
        portal: &mut impl Stream,
        stream: &mut impl Stream,
    ) -> io::Result<()> {
        let reply: Reply = read_json(portal)?;
        if !reply.ok {
            return write_json(stream, &reply);
        }
        let body = Body {
            signature: reply.signature.clone().unwrap_or_default(),
            bytes: expect_frame(portal)?,
        };
        if let Caller::Machine(machine) = caller {
            self.grants.grant(person.holds(machine), interface, &body);
        }
        write_json(stream, &reply)?;
        write_frame(stream, &body.bytes)
    }
}
