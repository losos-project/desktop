//! `losos-portal forward`: the portal backend xdg-desktop-portal finds as
//! `org.freedesktop.impl.portal.desktop.losos`, on the host and in every
//! machine, for the portals whose dialogs run in the portal machine
//! ([`crate::PORTALS`]). Each request goes to the host's relay as it came,
//! and its answer comes back to the frontend.
//!
//! In a machine, files cross too. A file the person picked is copied in
//! before the app hears of it, and the app is handed the copy, which is
//! written back to the host whenever the app saves it ([`Staging`]). A
//! picture for the wallpaper goes the other way. On the host none of that
//! is needed: the portal machine sees the person's home at the same paths.

mod connection;
mod describe;
mod handover;
mod request;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;

use crossbeam_channel::Sender;
use miette::{Context, IntoDiagnostic, Result};
use tracing::{debug, info, warn};
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;

pub use connection::Relay;

use self::describe::{introspection, properties};
use self::request::request;
use crate::files::Staging;
use crate::slots::Slots;
use crate::{backend, BUS_NAME, PATH, REQUEST};

/// Where `forward` runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the host, reaching the relay over its socket.
    Host,
    /// In a machine, reaching it over vsock.
    Machine,
}

/// The requests running now, by their object path, each with the way to
/// withdraw it.
type Running = Arc<Mutex<HashMap<String, Sender<()>>>>;

pub fn run(place: Place) -> Result<()> {
    let bus = Connection::session()
        .into_diagnostic()
        .wrap_err("connecting to the session bus")?;
    // Listening before the name is ours, so no call is missed.
    let calls = MessageIterator::from(&bus);
    bus.request_name(BUS_NAME)
        .into_diagnostic()
        .wrap_err_with(|| format!("taking {BUS_NAME}"))?;
    let staging = match place {
        Place::Machine => Some(Arc::new(
            Staging::open()
                .into_diagnostic()
                .wrap_err("making the folder for files from the host")?,
        )),
        Place::Host => None,
    };
    if let Some(staging) = &staging {
        let staging = Arc::clone(staging);
        thread::spawn(move || staging.write_back(|| Relay::connect(place)));
    }
    info!(?place, "serving {BUS_NAME}");

    let running: Running = Arc::default();
    // More than anyone has dialogs open at once.
    let slots = Slots::new(64);
    for message in calls {
        let message = match message {
            Ok(m) => m,
            Err(e) => {
                warn!(error = %e, "session bus");
                continue;
            }
        };
        if message.message_type() != Type::MethodCall {
            continue;
        }
        let header = message.header();
        let (Some(path), Some(member)) = (header.path(), header.member()) else {
            continue;
        };
        let interface = header
            .interface()
            .map(|i| i.to_string())
            .unwrap_or_default();
        let (path, member) = (path.to_string(), member.to_string());
        let answered = match (interface.as_str(), member.as_str()) {
            ("org.freedesktop.DBus.Properties", "GetAll") => {
                let iface: String = message.body().deserialize().unwrap_or_default();
                bus.reply(&header, &properties(&iface))
            }
            ("org.freedesktop.DBus.Properties", "Get") => {
                let (iface, name): (String, String) =
                    message.body().deserialize().unwrap_or_default();
                match properties(&iface).remove(name.as_str()) {
                    Some(value) => bus.reply(&header, &value),
                    None => bus.reply_dbus_error(
                        &header,
                        zbus::fdo::Error::UnknownProperty(format!("{iface} has no {name}")),
                    ),
                }
            }
            ("org.freedesktop.DBus.Introspectable", "Introspect") => {
                bus.reply(&header, &introspection(&path))
            }
            ("org.freedesktop.DBus.Peer", "Ping") => bus.reply(&header, &()),
            ("org.freedesktop.DBus.Peer", "GetMachineId") => bus.reply(
                &header,
                &std::fs::read_to_string("/etc/machine-id")
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
            ),
            (REQUEST, "Close") => {
                if let Some(close) = running.lock().unwrap().remove(&path) {
                    let _ = close.send(());
                }
                bus.reply(&header, &())
            }
            (interface, _) if path == PATH && backend(interface).is_some() => {
                let Some(slot) = slots.take() else {
                    warn!(%interface, %member, "refused: too many requests");
                    let busy = zbus::fdo::Error::LimitsExceeded("too many portal requests".into());
                    let _ = bus.reply_dbus_error(&header, busy);
                    continue;
                };
                let (bus, running, staging) = (bus.clone(), Arc::clone(&running), staging.clone());
                let message = message.clone();
                thread::spawn(move || {
                    let _slot = slot;
                    request(&bus, &message, place, staging.as_deref(), &running);
                });
                Ok(())
            }
            _ => bus.reply_dbus_error(
                &header,
                zbus::fdo::Error::UnknownMethod(format!("{interface}.{member} is not served here")),
            ),
        };
        if let Err(e) = answered {
            debug!(error = %e, "reply");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
