//! The backends on the portal machine's session bus, and the requests put
//! to them.

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;

use tracing::info;
use zbus::blocking::Connection;

use super::withdrawal::Withdrawal;
use crate::question::Question;
use crate::stream::Stream;
use crate::{
    backend, expect_frame, read_json, write_frame, write_json, Body, Reply, Request, FRONTEND, PATH,
};

/// The backends, asked as the frontend asks them.
pub(super) struct Backends {
    bus: Connection,
    /// Counts the requests: each has an object path of its own on this bus,
    /// where its backend serves the object that `Close` reaches.
    requests: AtomicU64,
}

impl Backends {
    /// Takes the frontend's name on `bus`: derisk's backend refuses everyone
    /// else, and this machine has no frontend.
    pub(super) fn on(bus: Connection) -> zbus::Result<Backends> {
        // Answers whoever takes this for the frontend and asks it something,
        // with an error, so nobody waits for it.
        let _ = bus.object_server();
        bus.request_name(FRONTEND)?;
        Ok(Backends {
            bus,
            requests: AtomicU64::new(0),
        })
    }

    /// Puts the request on `stream` to its backend and sends the answer.
    pub(super) fn answer(&self, mut stream: impl Stream) -> io::Result<()> {
        let Request::Call {
            interface,
            method,
            signature,
            caller,
        } = read_json(&mut stream)?
        else {
            return write_json(&mut stream, &Reply::failed("only calls are served here"));
        };
        let body = Body {
            signature,
            bytes: expect_frame(&mut stream)?,
        };
        let Some(backend) = backend(&interface) else {
            return write_json(
                &mut stream,
                &Reply::error(
                    "org.freedesktop.DBus.Error.UnknownInterface",
                    format!("{interface} is not served here"),
                ),
            );
        };
        let handle = format!(
            "{PATH}/request/losos_portal/r{}",
            self.requests.fetch_add(1, Ordering::Relaxed)
        );
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let question = Question {
            interface: &interface,
            method: &method,
            machine: caller.as_deref(),
            home: &home,
        };
        let body = match question.prepare(&body, &handle) {
            Ok(body) => body,
            Err(e) => return write_json(&mut stream, &Reply::failed(e)),
        };
        info!(%interface, %method, caller = caller.as_deref().unwrap_or("host"), "request");

        let answered = Arc::new(AtomicBool::new(false));
        let withdrawal = Withdrawal {
            bus: self.bus.clone(),
            backend,
            handle,
            answered: Arc::clone(&answered),
        };
        let relay = stream.try_clone()?;
        thread::spawn(move || withdrawal.wait(relay));

        let answer = self.call(backend, &interface, &method, &body);
        answered.store(true, Ordering::SeqCst);
        let sent = Self::send(&mut stream, answer);
        // Ends the thread that waits for a `close` as well.
        stream.shutdown();
        sent
    }

    fn send(stream: &mut impl Stream, answer: zbus::Result<Body>) -> io::Result<()> {
        match answer {
            Ok(body) => {
                let reply = Reply {
                    signature: Some(body.signature),
                    ..Reply::ok()
                };
                write_json(stream, &reply)?;
                write_frame(stream, &body.bytes)?;
            }
            Err(zbus::Error::MethodError(name, message, _)) => {
                write_json(
                    stream,
                    &Reply::error(name.as_str(), message.unwrap_or_default()),
                )?;
            }
            Err(e) => write_json(stream, &Reply::failed(e))?,
        }
        stream.flush()
    }

    fn call(
        &self,
        backend: &str,
        interface: &str,
        method: &str,
        body: &Body,
    ) -> zbus::Result<Body> {
        // No timeout: a dialog stays up for as long as the person leaves it.
        let reply = if body.signature.is_empty() {
            self.bus
                .call_method(Some(backend), PATH, Some(interface), method, &())?
        } else {
            self.bus.call_method(
                Some(backend),
                PATH,
                Some(interface),
                method,
                &body.structure()?,
            )?
        };
        Body::of(&reply)
    }
}
