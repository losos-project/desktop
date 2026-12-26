//! Flatpak's own portal, as the app sees it on the session bus.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use zbus::message::{Flags, Header, Type};

use crate::message::Message;
use crate::session::Session;

mod client;
mod keep;

pub use client::Client;
pub use keep::{keep, route};

/// The well-known name, which zypak and `flatpak-spawn` call.
pub const NAME: &str = "org.freedesktop.portal.Flatpak";
/// How the app knows the portal: a unique name the host's bus never has.
pub const OWNER: &str = ":1.losos";
const DBUS: &str = "org.freedesktop.DBus";

/// Whether `header` is a call for the machine's Flatpak portal.
pub fn is(header: &Header<'_>) -> bool {
    header.message_type() == Type::MethodCall
        && header.destination().is_some_and(|name| {
            let name = name.as_str();
            name == NAME || name == OWNER
        })
}

/// Whether it asks the bus if that portal's name is there.
pub fn asks(header: &Header<'_>, message: &Message) -> bool {
    header.message_type() == Type::MethodCall
        && header
            .destination()
            .is_some_and(|name| name.as_str() == DBUS)
        && header
            .interface()
            .is_none_or(|interface| interface.as_str() == DBUS)
        && header.member().is_some_and(|member| {
            matches!(
                member.as_str(),
                "GetNameOwner" | "NameHasOwner" | "StartServiceByName"
            )
        })
        && names_us(message)
}

/// Answers those questions: the name is ours, on this connection.
pub fn answer<D>(session: &Session<'_, D>, header: &Header<'_>) -> zbus::Result<()> {
    match header.member().map(zbus::names::MemberName::as_str) {
        Some("GetNameOwner") => session.reply(header, DBUS, &OWNER),
        Some("NameHasOwner") => session.reply(header, DBUS, &true),
        Some("StartServiceByName") => session.reply(header, DBUS, &2_u32),
        _ => Ok(()),
    }
}

static BUS: Mutex<Option<PathBuf>> = Mutex::new(None);

#[cfg(test)]
pub(crate) static TESTS: Mutex<()> = Mutex::new(());

/// Where the machine's portal bus listens, if the guest named the app.
pub fn bus() -> Option<PathBuf> {
    BUS.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .or_else(|| {
            let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
            let app = std::env::var_os("LOSOS_APP_MACHINE_APP")?;
            Some(
                PathBuf::from(runtime)
                    .join("app")
                    .join(app)
                    .join("portal-bus"),
            )
        })
}

#[cfg(test)]
fn with_bus<T>(path: PathBuf, run: impl FnOnce() -> T) -> T {
    *BUS.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    let result = run();
    *BUS.lock().unwrap_or_else(PoisonError::into_inner) = None;
    result
}

fn names_us(message: &Message) -> bool {
    if let Ok((name, _)) = message.body().deserialize::<String>() {
        return name == NAME;
    }
    message
        .body()
        .deserialize::<(String, u32)>()
        .is_ok_and(|((name, _), _)| name == NAME)
}

fn missing() -> zbus::Error {
    zbus::Error::InvalidField
}

/// `message` as a call on the portal bus.
pub(crate) fn as_call(
    header: &Header<'_>,
    message: &Message,
    serial: NonZeroU32,
) -> zbus::Result<zbus::Message> {
    let mut call = zbus::Message::method_call(
        header.path().ok_or_else(missing)?,
        header.member().ok_or_else(missing)?,
    )?
    .destination(NAME)?
    .serial(serial);
    if let Some(interface) = header.interface() {
        call = call.interface(interface.to_owned())?;
    }
    if header.primary().flags().contains(Flags::NoReplyExpected) {
        call = call.with_flags(Flags::NoReplyExpected)?;
    }
    match message.fields()? {
        None => call.build(&()),
        Some(fields) => call.build(&fields),
    }
}

/// The portal's reply, as the app should see it.
pub(crate) fn for_app(
    call: &Header<'_>,
    reply: &Message,
    dest: Option<&zbus::names::BusName<'_>>,
) -> zbus::Result<zbus::Message> {
    let header = reply.header()?;
    let mut answer = if header.message_type() == Type::Error {
        zbus::Message::error(call, header.error_name().ok_or_else(missing)?)?
    } else {
        zbus::Message::method_return(call)?
    };
    answer = answer.sender(OWNER)?;
    if let Some(dest) = dest {
        answer = answer.destination(dest.to_owned())?;
    }
    match reply.fields()? {
        None => answer.build(&()),
        Some(fields) => answer.build(&fields),
    }
}

/// A signal of the portal's, as the app should see it.
pub(crate) fn signal<D>(session: &Session<'_, D>, message: &Message) -> zbus::Result<()> {
    let header = message.header()?;
    let mut signal = zbus::Message::signal(
        header.path().ok_or_else(missing)?,
        header.interface().ok_or_else(missing)?,
        header.member().ok_or_else(missing)?,
    )?
    .sender(OWNER)?;
    if let Some(name) = session.name.get() {
        signal = signal.destination(name.clone())?;
    }
    let signal = match message.fields()? {
        None => signal.build(&())?,
        Some(fields) => signal.build(&fields)?,
    };
    Ok(session.write_message(&signal)?)
}

#[cfg(test)]
mod live;
#[cfg(test)]
mod tests;
