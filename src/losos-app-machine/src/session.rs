//! An app's connection to the session bus, inside the machine.

use std::io::{BufReader, Read, Result, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;

use zbus::message::{Flags, Header, Type};
use zbus::names::BusName;
use zbus::zvariant::DynamicType;

use crate::auth::Auth;
use crate::files::Files;
use crate::message::Message;
use crate::portal::{self, Client};

/// Carries whole messages between an app and the host's proxy. Calls for
/// Flatpak's portal go to the machine's own, with their open files.
pub struct Session<'a, D> {
    pub app: &'a UnixStream,
    /// Connects to the host's `Secrets`.
    pub dial: D,
    pub auth: Auth,
    pub name: OnceLock<BusName<'static>>,
    pub writing: Mutex<()>,
    pub portal: OnceLock<Client>,
}

impl<'a, D> Session<'a, D> {
    pub fn with(app: &'a UnixStream, dial: D) -> Self {
        Self {
            app,
            dial,
            auth: Auth::default(),
            name: OnceLock::new(),
            writing: Mutex::new(()),
            portal: OnceLock::new(),
        }
    }

    pub fn write(&self, bytes: &[u8]) -> Result<()> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        Files::send(self.app, bytes, &[] as &[OwnedFd])
    }

    pub fn write_message(&self, message: &zbus::Message) -> Result<()> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let data = message.data();
        Files::send(self.app, data, data.fds())
    }

    /// Answers a call, if it waits for an answer.
    pub fn reply<B: serde::Serialize + DynamicType>(
        &self,
        call: &Header<'_>,
        sender: &str,
        body: &B,
    ) -> zbus::Result<()> {
        Self::finish(call, |call| {
            let mut answer = zbus::Message::method_return(call)?;
            if let Some(name) = self.name.get() {
                answer = answer.destination(name)?;
            }
            Ok(self.write(answer.sender(sender)?.build(body)?.data())?)
        })
    }

    /// Answers a call with an error, if it waits for an answer.
    pub fn refuse(&self, call: &Header<'_>, error: &str, text: &str) -> zbus::Result<()> {
        Self::finish(call, |call| {
            let mut answer = zbus::Message::error(call, error)?;
            if let Some(name) = self.name.get() {
                answer = answer.destination(name)?;
            }
            Ok(self.write(
                answer
                    .sender("org.freedesktop.DBus")?
                    .build(&(text,))?
                    .data(),
            )?)
        })
    }

    fn finish(
        call: &Header<'_>,
        write: impl FnOnce(&Header<'_>) -> zbus::Result<()>,
    ) -> zbus::Result<()> {
        if call.message_type() != Type::MethodCall
            || call.primary().flags().contains(Flags::NoReplyExpected)
        {
            return Ok(());
        }
        write(call)
    }
}

impl<D: Fn() -> Result<S> + Sync, S: Read> Session<'_, D> {
    /// Until either side ends; `end` then has the bus's side end too.
    pub fn run(&self, from_bus: impl Read + Send, to_bus: impl Write, end: impl FnOnce()) {
        thread::scope(|scope| {
            let (ready, wait) = std::sync::mpsc::channel();
            self.start_portal(scope, ready);
            scope.spawn(|| {
                let _ = self.to_app(BufReader::new(from_bus));
                let _ = self.app.shutdown(Shutdown::Write);
            });
            let _ = wait.recv();
            let _ = self.to_bus(to_bus, |message, files| {
                scope.spawn(move || portal::keep(self, &message, files));
            });
            if let Some(client) = self.portal.get() {
                client.end();
            }
            end();
        });
    }

    fn start_portal<'s>(
        &'s self,
        scope: &'s thread::Scope<'s, '_>,
        ready: std::sync::mpsc::Sender<()>,
    ) {
        if self.portal.get().is_some() {
            let _ = ready.send(());
            scope.spawn(|| self.portal.get().expect("already connected").receive(self));
            return;
        }
        scope.spawn(move || match Client::connect() {
            Ok(client) => {
                let _ = self.portal.set(client);
                let _ = ready.send(());
                self.portal.get().expect("just set").receive(self);
            }
            Err(error) => {
                tracing::warn!(%error, "the app cannot start sandboxed programs of its own");
                let _ = ready.send(());
            }
        });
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
            if let Some(message) = portal::route(self, message, files, &keep) {
                to.write_all(message.bytes())?;
            }
        }
        Ok(())
    }

    fn first(from: &mut impl Read) -> Result<Option<u8>> {
        let mut byte = [0];
        Ok((from.read(&mut byte)? == 1).then_some(byte[0]))
    }
}

#[cfg(test)]
mod tests;
