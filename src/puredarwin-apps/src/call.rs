//! A connection to the machine's app server.

use std::{
    io::{self, BufRead as _, BufReader, Read as _, Write as _},
    os::unix::net::UnixStream,
    time::Duration,
};

use app_windows_protocol::{self as protocol, AppInfo, Launch, Message};

use crate::{Machine, Port};

/// A connection.
#[derive(Debug)]
pub struct Call(BufReader<UnixStream>);

impl Call {
    /// How long a machine that is up takes to answer, at most.
    const KNOCK: Duration = Duration::from_millis(1500);
    /// And to list its apps, which it reads from its disk.
    const PATIENCE: Duration = Duration::from_secs(20);

    /// Connects. vhost-device-vsock is asked for the port in a line of text,
    /// and says OK once the machine has answered.
    ///
    /// # Errors
    /// If the machine is off, or its app server is not up yet.
    pub fn to(machine: &Machine) -> io::Result<Self> {
        let mut stream = UnixStream::connect(machine.door())?;
        stream.set_read_timeout(Some(Self::KNOCK))?;
        writeln!(stream, "CONNECT {}", Port::Apps as u32)?;
        let mut stream = BufReader::new(stream);
        let mut line = String::new();
        stream.by_ref().take(64).read_line(&mut line)?;
        if !line.starts_with("OK ") {
            return Err(io::Error::other("PureDarwin's app server is not up"));
        }
        Ok(Self(stream))
    }

    /// The machine's apps.
    ///
    /// # Errors
    /// If the connection ends, or the answer is something else.
    pub fn apps(&mut self) -> io::Result<Vec<AppInfo>> {
        self.0.get_ref().set_read_timeout(Some(Self::PATIENCE))?;
        self.send(&Message::ListApps)?;
        match protocol::read(&mut self.0)? {
            Message::Apps(apps) => Ok(apps),
            other => Err(Self::unexpected(other)),
        }
    }

    /// Starts an app that shows its windows at `port` here, and waits until it
    /// is over, which is when the machine hangs up.
    ///
    /// # Errors
    /// If the machine could not start it, and says why.
    pub fn run(mut self, id: &str, port: u32) -> io::Result<()> {
        self.send(&Message::Launch(Launch {
            id: id.to_owned(),
            windows: Some(port),
        }))?;
        self.0.get_ref().set_read_timeout(None)?;
        match protocol::read(&mut self.0) {
            Ok(message) => Err(Self::unexpected(message)),
            Err(_) => Ok(()),
        }
    }

    fn send(&mut self, message: &Message) -> io::Result<()> {
        protocol::write(self.0.get_mut(), message)
    }

    fn unexpected(message: Message) -> io::Error {
        match message {
            Message::Error(error) => io::Error::other(error.message),
            other => io::Error::other(format!("PureDarwin answered with {other:?}")),
        }
    }
}
