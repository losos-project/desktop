//! Which session-bus messages stay in the machine.

use std::os::fd::OwnedFd;
use std::thread::Scope;

use crate::message::Message;
use crate::retrieval::Retrieval;
use crate::session::Session;
use crate::taken;

use super::{answer, asks, is};

/// `None` when `message` stays here: the app's names, the portal, a secret,
/// or a file.
pub fn route<D>(
    session: &Session<'_, D>,
    message: Message,
    files: Vec<OwnedFd>,
    keep: &impl Fn(Message, Vec<OwnedFd>),
) -> Option<Message> {
    if message
        .header()
        .is_ok_and(|h| taken::is(session, &h, &message))
    {
        if let Ok(header) = message.header() {
            let _ = taken::answer(session, &header);
        }
        return None;
    }
    let ours = || session.portal.get().is_some() || super::bus().is_some_and(|bus| bus.exists());
    if message.header().is_ok_and(|h| asks(&h, &message)) && ours() {
        if let Ok(header) = message.header() {
            let _ = answer(session, &header);
        }
        return None;
    }
    if message.header().is_ok_and(|h| is(&h)) && ours() {
        keep(message.with_files(files), Vec::new());
        return None;
    }
    if files.is_empty() {
        Some(message)
    } else {
        keep(message, files);
        None
    }
}

/// Answers a call that stayed here.
pub fn keep<'s, D, S>(
    session: &'s Session<'_, D>,
    scope: &'s Scope<'s, '_>,
    message: &Message,
    files: Vec<OwnedFd>,
) where
    D: Fn() -> std::io::Result<S> + Sync,
    S: std::io::Read,
{
    let kept = message.header().and_then(|header| {
        if is(&header) {
            let portal = session.portal(scope).map_err(zbus::Error::from);
            portal
                .and_then(|portal| portal.call(session, message))
                .or_else(|error| {
                    tracing::warn!(%error, "the app cannot start sandboxed programs of its own");
                    session.refuse(
                        &header,
                        "org.freedesktop.DBus.Error.Failed",
                        "the machine's Flatpak portal does not answer",
                    )
                })
        } else if Retrieval::is(&header) {
            Retrieval {
                session,
                message,
                header,
            }
            .run(files)
        } else {
            session.refuse(
                &header,
                "org.freedesktop.DBus.Error.NotSupported",
                "an open file cannot leave the app's machine",
            )
        }
    });
    if let Err(error) = kept {
        tracing::warn!(%error, "a kept message had no answer");
    }
}
