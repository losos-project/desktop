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
mod running;

use std::sync::Arc;
use std::thread;

use miette::{Context, IntoDiagnostic, Result};
use tracing::{debug, info, warn};
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;

pub use connection::Relay;

use self::describe::{introspection, properties};
use self::request::Asked;
use self::running::Running;
use crate::files::Staging;
use crate::slots::{Slot, Slots};
use crate::{backend, BUS_NAME, PATH, REQUEST};

/// Where `forward` runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the host, reaching the relay over its socket.
    Host,
    /// In a machine, reaching it over vsock.
    Machine,
}

/// Serves the backend for as long as the session bus is there.
///
/// # Errors
/// If the bus or the backend's name on it cannot be had, or in a machine the
/// folder for the host's files cannot be made.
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

    let backend = Backend {
        bus,
        place,
        staging,
        running: Running::default(),
        // More than anyone has dialogs open at once.
        slots: Slots::new(64),
    };
    for message in calls {
        match message {
            Ok(message) => {
                if let Err(e) = backend.handle(&message) {
                    debug!(error = %e, "reply");
                }
            }
            Err(e) => warn!(error = %e, "session bus"),
        }
    }
    Ok(())
}

/// The backend on the session bus, and the requests it has running.
struct Backend {
    bus: Connection,
    place: Place,
    /// In a machine, the copies of the host's files.
    staging: Option<Arc<Staging>>,
    running: Running,
    slots: Slots,
}

impl Backend {
    /// Answers one call; the relay's answers come later, from a thread.
    fn handle(&self, message: &zbus::Message) -> zbus::Result<()> {
        if message.message_type() != Type::MethodCall {
            return Ok(());
        }
        let header = message.header();
        let (Some(path), Some(member)) = (header.path(), header.member()) else {
            return Ok(());
        };
        let interface = header
            .interface()
            .map(ToString::to_string)
            .unwrap_or_default();
        // The frontend asks for a request's properties to learn whether it
        // can close it yet.
        let exists = path == PATH || self.running.has(path);
        let bus = &self.bus;
        match (interface.as_str(), member.as_str()) {
            ("org.freedesktop.DBus.Properties" | REQUEST, _) if !exists => bus.reply_dbus_error(
                &header,
                zbus::fdo::Error::UnknownObject(format!("nothing is at {path}")),
            ),
            ("org.freedesktop.DBus.Properties", "GetAll") => {
                let iface: String = message.body().deserialize().unwrap_or_default();
                bus.reply(&header, &properties(path, &iface))
            }
            ("org.freedesktop.DBus.Properties", "Get") => {
                let (iface, name): (String, String) =
                    message.body().deserialize().unwrap_or_default();
                match properties(path, &iface).remove(name.as_str()) {
                    Some(value) => bus.reply(&header, &value),
                    None => bus.reply_dbus_error(
                        &header,
                        zbus::fdo::Error::UnknownProperty(format!("{iface} has no {name}")),
                    ),
                }
            }
            ("org.freedesktop.DBus.Introspectable", "Introspect") => {
                bus.reply(&header, &introspection(path))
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
                self.running.close(path);
                bus.reply(&header, &())
            }
            (interface, _) if path == PATH && backend(interface).is_some() => {
                let Some(slot) = self.slots.take() else {
                    warn!(%interface, %member, "refused: too many requests");
                    let busy = zbus::fdo::Error::LimitsExceeded("too many portal requests".into());
                    return bus.reply_dbus_error(&header, busy);
                };
                self.ask(message, slot);
                Ok(())
            }
            (interface, member) => bus.reply_dbus_error(
                &header,
                zbus::fdo::Error::UnknownMethod(format!("{interface}.{member} is not served here")),
            ),
        }
    }

    /// Takes a portal's request to the relay, on a thread that holds `slot`.
    fn ask(&self, message: &zbus::Message, slot: Slot) {
        let asked = Asked::new(message, &self.running);
        let (bus, place, staging) = (self.bus.clone(), self.place, self.staging.clone());
        thread::spawn(move || {
            let _slot = slot;
            asked.answer(&bus, place, staging.as_deref());
        });
    }
}

#[cfg(test)]
mod tests;
