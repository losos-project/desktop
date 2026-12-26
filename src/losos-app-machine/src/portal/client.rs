//! A client of the machine's portal bus.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::num::NonZeroU32;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use zbus::message::{Flags, Type};

use super::{NAME, as_call, for_app, signal};
use crate::auth::Auth;
use crate::files::Files;
use crate::message::Message;
use crate::session::Session;

/// One connection to the portal bus, with a thread that reads it.
pub struct Client {
    to_bus: UnixStream,
    from_bus: UnixStream,
    serial: AtomicU32,
    pending: Mutex<HashMap<u32, Sender<Message>>>,
}

impl Client {
    /// Connects, says Hello, and asks for the portal's signals.
    pub fn connect() -> io::Result<Self> {
        let path = super::bus().ok_or_else(|| io::Error::other("no folder for the portal bus"))?;
        Self::of(Self::dial(&path)?)
    }

    pub(crate) fn of(bus: UnixStream) -> io::Result<Self> {
        #[cfg(test)]
        bus.set_read_timeout(Some(Duration::from_secs(2)))?;
        let client = Self {
            to_bus: bus.try_clone()?,
            from_bus: bus,
            serial: AtomicU32::new(3),
            pending: Mutex::new(HashMap::new()),
        };
        client.auth()?;
        client.hello()?;
        Ok(client)
    }

    /// Ends the bus so the thread that reads it can stop.
    pub fn end(&self) {
        let _ = self.to_bus.shutdown(Shutdown::Both);
        let _ = self.from_bus.shutdown(Shutdown::Both);
    }

    /// Reads replies and signals until the bus ends.
    pub fn receive<D>(&self, session: &Session<'_, D>) {
        while let Ok(message) = Self::read(&self.from_bus) {
            let Ok(header) = message.header() else {
                continue;
            };
            if let Some(serial) = header.reply_serial() {
                self.deliver(serial.get(), message);
                continue;
            }
            if header.message_type() == Type::Signal
                && header.interface().is_some_and(|name| name.as_str() == NAME)
            {
                let _ = signal(session, &message);
            }
        }
    }

    /// Sends `message` to the portal and, unless it asked for none, its reply.
    pub fn call<D>(&self, session: &Session<'_, D>, message: &Message) -> zbus::Result<()> {
        let header = message.header()?;
        let serial = self.next();
        let silent = header.primary().flags().contains(Flags::NoReplyExpected);
        let from = if silent {
            None
        } else {
            let (into, from) = mpsc::channel();
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(serial.get(), into);
            Some(from)
        };
        self.send(&as_call(&header, message, serial)?)?;
        let Some(from) = from else {
            return Ok(());
        };
        let reply = from
            .recv()
            .map_err(|_| io::Error::other("the portal bus ended"))?;
        let dest = session.name.get();
        Ok(session.write_message(&for_app(&header, &reply, dest)?)?)
    }

    fn dial(path: &std::path::Path) -> io::Result<UnixStream> {
        let mut last = io::Error::from(io::ErrorKind::NotFound);
        for _ in 0..50 {
            match UnixStream::connect(path) {
                Ok(bus) => return Ok(bus),
                Err(error) if recoverable(&error) => last = error,
                Err(error) => return Err(error),
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err(last)
    }

    fn auth(&self) -> io::Result<()> {
        let uid = rustix::process::getuid().as_raw();
        let hex: String = uid.to_string().bytes().fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
        let mut bus = &self.to_bus;
        bus.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;
        if !Self::line(&self.from_bus)?.starts_with(b"OK ") {
            return Err(io::Error::other("the portal bus refused us"));
        }
        bus.write_all(b"NEGOTIATE_UNIX_FD\r\n")?;
        if Self::line(&self.from_bus)? != b"AGREE_UNIX_FD\r\n" {
            tracing::warn!("the portal bus does not pass open files");
        }
        bus.write_all(b"BEGIN\r\n")
    }

    fn hello(&self) -> io::Result<()> {
        self.dbus("Hello", NonZeroU32::MIN, &())?;
        let _ = Self::read(&self.from_bus)?;
        let rule = format!("type='signal',interface='{NAME}'");
        self.dbus("AddMatch", TWO, &rule.as_str())?;
        let _ = Self::read(&self.from_bus)?;
        Ok(())
    }

    fn dbus<B: serde::Serialize + zbus::zvariant::DynamicType>(
        &self,
        member: &str,
        serial: NonZeroU32,
        body: &B,
    ) -> io::Result<()> {
        let call = zbus::Message::method_call("/org/freedesktop/DBus", member)
            .and_then(|call| call.destination("org.freedesktop.DBus"))
            .and_then(|call| call.interface("org.freedesktop.DBus"))
            .map(|call| call.serial(serial))
            .and_then(|call| call.build(body))
            .map_err(io::Error::other)?;
        self.send(&call)
    }

    fn send(&self, message: &zbus::Message) -> io::Result<()> {
        let data = message.data();
        Files::send(&self.to_bus, data, data.fds())
    }

    fn read(from: &UnixStream) -> io::Result<Message> {
        let mut files = Files::from(from);
        let mut first = [0];
        files.read_exact(&mut first)?;
        Ok(Message::read(first[0], &mut files)?.with_files(files.received()))
    }

    fn line(from: &UnixStream) -> io::Result<Vec<u8>> {
        let mut first = [0];
        let mut from = from;
        from.read_exact(&mut first)?;
        Auth::line(first[0], &mut from)
    }

    fn deliver(&self, serial: u32, message: Message) {
        if let Some(into) = self
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&serial)
        {
            let _ = into.send(message);
        }
    }

    fn next(&self) -> NonZeroU32 {
        let serial = self.serial.fetch_add(1, Ordering::Relaxed);
        NonZeroU32::new(serial).unwrap_or(NonZeroU32::MIN)
    }
}

const TWO: NonZeroU32 = NonZeroU32::new(2).unwrap();

fn recoverable(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}
