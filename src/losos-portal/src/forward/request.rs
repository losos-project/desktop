//! One request on its way to the relay, and its answer on the way back.

use std::io;
use std::thread;

use crossbeam_channel::bounded;
use tracing::{debug, warn};
use zbus::blocking::Connection;
use zvariant::Value;

use super::handover::{incoming, outgoing};
use super::{Place, Relay, Running};
use crate::files::Staging;
use crate::{read_json, write_frame, write_json, Body, Reply, Request, CLOSE};

/// One request, from the frontend to the relay and back.
pub(super) fn request(
    bus: &Connection,
    message: &zbus::Message,
    place: Place,
    staging: Option<&Staging>,
    running: &Running,
) {
    let header = message.header();
    let interface = header
        .interface()
        .map(|i| i.to_string())
        .unwrap_or_default();
    let method = header.member().map(|m| m.to_string()).unwrap_or_default();
    let reply = (|| -> std::result::Result<Body, Box<Reply>> {
        let body = Body::of(message).map_err(fail)?;
        let mut fields: Vec<Value> = body
            .fields()
            .map_err(fail)?
            .into_iter()
            .map(Value::from)
            .collect();
        let handle = match fields.first() {
            Some(Value::ObjectPath(path)) => Some(path.to_string()),
            _ => None,
        };
        outgoing(&interface, &method, &mut fields, place)?;
        let body = Body::from_fields(fields).map_err(fail)?;

        let mut relay = Relay::connect(place)
            .map_err(|e| fail(format!("cannot reach the portal relay: {e}")))?;
        write_json(
            &mut relay,
            &Request::Call {
                interface: interface.clone(),
                method: method.clone(),
                signature: body.signature.clone(),
                caller: None,
            },
        )
        .and_then(|_| write_frame(&mut relay, &body.bytes))
        .map_err(fail)?;

        // Withdrawn by the frontend: say so to the relay.
        let (close, closed) = bounded::<()>(1);
        if let Some(handle) = &handle {
            running.lock().unwrap().insert(handle.clone(), close);
        }
        let mut closer = relay.try_clone().map_err(fail)?;
        thread::spawn(move || {
            if closed.recv().is_ok() {
                let _ = write_frame(&mut closer, CLOSE);
            }
        });
        let answer: std::result::Result<Reply, io::Error> = read_json(&mut relay);
        if let Some(handle) = &handle {
            running.lock().unwrap().remove(handle);
        }
        let answer = answer.map_err(fail)?;
        if !answer.ok {
            return Err(Box::new(answer));
        }
        let body = Body {
            signature: answer.signature.unwrap_or_default(),
            bytes: crate::expect_frame(&mut relay).map_err(fail)?,
        };
        match staging {
            Some(staging) => incoming(&interface, &method, body, staging, place),
            None => Ok(body),
        }
    })();
    let sent = match reply {
        Ok(body) if body.signature.is_empty() => bus.reply(&header, &()),
        Ok(body) => match body.structure() {
            Ok(structure) => bus.reply(&header, &structure),
            Err(e) => bus.reply_dbus_error(&header, zbus::fdo::Error::Failed(e.to_string())),
        },
        Err(reply) => {
            let reply = *reply;
            let name = reply
                .error
                .unwrap_or_else(|| "org.freedesktop.DBus.Error.Failed".to_owned());
            let text = reply.message.unwrap_or_default();
            warn!(%interface, %method, error = %name, message = %text, "request failed");
            match zbus::Message::error(&header, name.as_str()).and_then(|b| b.build(&(text,))) {
                Ok(error) => bus.send(&error),
                Err(e) => Err(e),
            }
        }
    };
    if let Err(e) = sent {
        debug!(error = %e, "reply");
    }
}

pub(super) fn fail(error: impl std::fmt::Display) -> Box<Reply> {
    Box::new(Reply::failed(error))
}
