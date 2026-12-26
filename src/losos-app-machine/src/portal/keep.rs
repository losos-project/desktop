//! Which session-bus messages stay in the machine.

use std::os::fd::OwnedFd;

use crate::message::Message;
use crate::retrieval::Retrieval;
use crate::session::Session;

use super::{answer, asks, is};

/// `None` when `message` stays here: the portal, a secret, or a file.
pub fn route<D>(
    session: &Session<'_, D>,
    message: Message,
    files: Vec<OwnedFd>,
    keep: &impl Fn(Message, Vec<OwnedFd>),
) -> Option<Message> {
    let ours = session.portal.get().is_some();
    if ours && message.header().is_ok_and(|h| asks(&h, &message)) {
        if let Ok(header) = message.header() {
            let _ = answer(session, &header);
        }
        return None;
    }
    if ours && message.header().is_ok_and(|h| is(&h)) {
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
pub fn keep<D, S>(session: &Session<'_, D>, message: &Message, files: Vec<OwnedFd>)
where
    D: Fn() -> std::io::Result<S> + Sync,
    S: std::io::Read,
{
    let kept = message.header().and_then(|header| {
        if is(&header) {
            session
                .portal
                .get()
                .ok_or(zbus::Error::InvalidField)?
                .call(session, message)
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
