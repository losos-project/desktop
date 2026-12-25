//! One request on its way to the relay, and its answer on the way back.

use std::io;
use std::thread;

use tracing::{debug, warn};
use zbus::blocking::Connection;
use zvariant::Value;

use super::handover::{incoming, outgoing};
use super::running::{InProgress, Running};
use super::{Place, Relay};
use crate::files::Staging;
use crate::{read_json, write_frame, write_json, Body, Reply, Request, CLOSE};

type Answer = std::result::Result<Body, Box<Reply>>;

/// One request of the frontend's.
pub(super) struct Asked {
    message: zbus::Message,
    interface: String,
    method: String,
    fields: std::result::Result<Vec<Value<'static>>, Box<Reply>>,
    /// Its object, unless it came without a path for one.
    progress: Option<InProgress>,
}

impl Asked {
    /// The request `message` makes, which can be withdrawn from here on.
    pub(super) fn new(message: &zbus::Message, running: &Running) -> Asked {
        let header = message.header();
        let fields = Body::of(message)
            .and_then(|body| body.fields())
            .map(|fields| fields.into_iter().map(Value::from).collect::<Vec<_>>())
            .map_err(fail);
        let progress = match fields.as_deref() {
            Ok([Value::ObjectPath(path), ..]) => Some(running.begin(path.as_str())),
            _ => None,
        };
        Asked {
            message: message.clone(),
            interface: header
                .interface()
                .map(|i| i.to_string())
                .unwrap_or_default(),
            method: header.member().map(|m| m.to_string()).unwrap_or_default(),
            fields,
            progress,
        }
    }

    /// Takes it to the relay and tells the frontend what came back.
    pub(super) fn answer(mut self, bus: &Connection, place: Place, staging: Option<&Staging>) {
        if let Some(Err(e)) = self.progress.as_ref().map(|p| p.announce(bus)) {
            debug!(error = %e, "Created");
        }
        let answer = self.ask(place, staging);
        // Its object goes before the answer does.
        drop(self.progress.take());
        if let Err(e) = self.reply(bus, answer) {
            debug!(error = %e, "reply");
        }
    }

    fn ask(&mut self, place: Place, staging: Option<&Staging>) -> Answer {
        let mut fields = std::mem::replace(&mut self.fields, Ok(Vec::new()))?;
        outgoing(&self.interface, &self.method, &mut fields, place)?;
        let body = Body::from_fields(fields).map_err(fail)?;
        let withdrawn = self.progress.as_ref().map(InProgress::withdrawn);
        // Withdrawn while its picture was sent: then there is nothing to ask.
        if withdrawn.as_ref().is_some_and(|w| w.try_recv().is_ok()) {
            return Err(Box::new(Reply::error(
                "org.freedesktop.portal.Error.Cancelled",
                "the app withdrew the request",
            )));
        }

        let mut relay = Relay::connect(place)
            .map_err(|e| fail(format!("cannot reach the portal relay: {e}")))?;
        write_json(
            &mut relay,
            &Request::Call {
                interface: self.interface.clone(),
                method: self.method.clone(),
                signature: body.signature.clone(),
                caller: None,
            },
        )
        .and_then(|()| write_frame(&mut relay, &body.bytes))
        .map_err(fail)?;

        // Withdrawn by the frontend: say so to the relay.
        if let Some(withdrawn) = withdrawn {
            let mut closer = relay.try_clone().map_err(fail)?;
            thread::spawn(move || {
                if withdrawn.recv().is_ok() {
                    let _ = write_frame(&mut closer, CLOSE);
                }
            });
        }
        let answer: io::Result<Reply> = read_json(&mut relay);
        let answer = answer.map_err(fail)?;
        if !answer.ok {
            return Err(Box::new(answer));
        }
        let body = Body {
            signature: answer.signature.unwrap_or_default(),
            bytes: crate::expect_frame(&mut relay).map_err(fail)?,
        };
        match staging {
            Some(staging) => incoming(&self.interface, &self.method, body, staging, || {
                Relay::connect(place)
            }),
            None => Ok(body),
        }
    }

    fn reply(&self, bus: &Connection, answer: Answer) -> zbus::Result<()> {
        let header = self.message.header();
        match answer {
            Ok(body) if body.signature.is_empty() => bus.reply(&header, &()),
            Ok(body) => match body.structure() {
                Ok(structure) => bus.reply(&header, &structure),
                Err(e) => bus.reply_dbus_error(&header, zbus::fdo::Error::Failed(e.to_string())),
            },
            Err(reply) => {
                let name = reply
                    .error
                    .unwrap_or_else(|| "org.freedesktop.DBus.Error.Failed".to_owned());
                let text = reply.message.unwrap_or_default();
                warn!(interface = %self.interface, method = %self.method, error = %name, message = %text, "request failed");
                let error = zbus::Message::error(&header, name.as_str())?.build(&(text,))?;
                bus.send(&error)
            }
        }
    }
}

pub(super) fn fail(error: impl std::fmt::Display) -> Box<Reply> {
    Box::new(Reply::failed(error))
}
