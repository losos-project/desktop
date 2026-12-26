//! An app's connection to the session bus, inside the machine.

use std::io::{BufReader, Read, Result, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;

use zbus::message::{Flags, Header, Type};
use zbus::names::BusName;

use crate::auth::Auth;
use crate::files::Files;
use crate::message::Message;
use crate::retrieval::Retrieval;

/// Carries whole messages between an app and the host's proxy. One with an
/// open file stays here: the app gets its secret if it asked for that, and
/// an error otherwise, where a bus that takes no files would have it lose
/// the connection or wait for ever.
pub struct Session<'a, D> {
    pub app: &'a UnixStream,
    /// Connects to the host's `Secrets`.
    pub dial: D,
    pub auth: Auth,
    /// The app's name on the bus, once the bus has told it.
    pub name: OnceLock<BusName<'static>>,
    /// Held for each message to the app, which come from more than one side.
    pub writing: Mutex<()>,
}

impl<'a, D: Fn() -> Result<S> + Sync, S: Read> Session<'a, D> {
    pub fn with(app: &'a UnixStream, dial: D) -> Self {
        Self {
            app,
            dial,
            auth: Auth::default(),
            name: OnceLock::new(),
            writing: Mutex::new(()),
        }
    }

    /// Until either side ends; `end` then has the bus's side end too.
    pub fn run(&self, from_bus: impl Read + Send, to_bus: impl Write, end: impl FnOnce()) {
        thread::scope(|scope| {
            scope.spawn(|| {
                let _ = self.to_app(BufReader::new(from_bus));
                let _ = self.app.shutdown(Shutdown::Write);
            });
            let _ = self.to_bus(to_bus, |message, files| {
                scope.spawn(move || self.keep(&message, files));
            });
            end();
        });
    }

    pub fn write(&self, bytes: &[u8]) -> Result<()> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut app = self.app;
        app.write_all(bytes)
    }

    fn to_app(&self, mut from: impl Read) -> Result<()> {
        while let Some(first) = Self::first(&mut from)? {
            if Message::endian(first).is_none() {
                self.write(&self.auth.for_app(Auth::line(first, &mut from)?))?;
                continue;
            }
            let message = Message::read(first, &mut from)?;
            if self.name.get().is_none()
                && let Ok(header) = message.header()
                && let Some(name) = header.destination()
            {
                let _ = self.name.set(name.to_owned());
            }
            self.write(message.bytes())?;
        }
        Ok(())
    }

    fn to_bus(&self, mut to: impl Write, keep: impl Fn(Message, Vec<OwnedFd>)) -> Result<()> {
        let mut from = Files::from(self.app);
        let mut talking = false;
        while let Some(first) = Self::first(&mut from)? {
            if !talking {
                let line = Auth::line(first, &mut from)?;
                talking = Auth::ends(&line);
                to.write_all(&self.auth.for_bus(line))?;
                continue;
            }
            let message = Message::read(first, &mut from)?;
            let files = from.received();
            if files.is_empty() {
                to.write_all(message.bytes())?;
            } else {
                keep(message, files);
            }
        }
        Ok(())
    }

    fn first(from: &mut impl Read) -> Result<Option<u8>> {
        let mut byte = [0];
        Ok((from.read(&mut byte)? == 1).then_some(byte[0]))
    }

    fn keep(&self, message: &Message, files: Vec<OwnedFd>) {
        let kept = message.header().and_then(|header| {
            if Retrieval::is(&header) {
                return Retrieval {
                    session: self,
                    message,
                    header,
                }
                .run(files);
            }
            self.refuse(
                &header,
                "org.freedesktop.DBus.Error.NotSupported",
                "an open file cannot leave the app's machine",
            )
        });
        if let Err(error) = kept {
            tracing::warn!(%error, "a message with an open file had no answer");
        }
    }

    /// Answers a call with an error, if it waits for an answer.
    pub fn refuse(&self, call: &Header<'_>, error: &str, text: &str) -> zbus::Result<()> {
        let flags = call.primary().flags();
        if call.message_type() != Type::MethodCall || flags.contains(Flags::NoReplyExpected) {
            return Ok(());
        }
        let mut answer = zbus::Message::error(call, error)?;
        if let Some(name) = self.name.get() {
            answer = answer.destination(name)?;
        }
        let answer = answer.sender("org.freedesktop.DBus")?.build(&(text,))?;
        Ok(self.write(answer.data())?)
    }
}

#[cfg(test)]
mod tests;
