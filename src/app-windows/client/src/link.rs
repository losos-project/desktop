//! The connection to a guest's app server: where it is, the token that
//! lets this host in, and a writer thread so nothing that sends ever waits
//! on the network.

use std::io::{BufReader, BufWriter, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use app_windows_protocol::secure::{Keys, Opened, Sealed};
use app_windows_protocol::{self as protocol, Hello, Message, Welcome};
use crossbeam_channel::{unbounded, Sender};

/// Which server, and the secret it was set up with.
#[derive(Clone, Debug)]
pub struct Target {
    pub server: String,
    pub token_file: PathBuf,
}

impl Target {
    /// Connects and says hello, and returns what the guest said back. The
    /// token is not sent: both ends prove to each other that they have it.
    pub fn dial(&self) -> Result<(Welcome, Writer, Reader), String> {
        let token = std::fs::read_to_string(&self.token_file)
            .map_err(|e| format!("reading the token from {}: {e}", self.token_file.display()))?;
        let address = self
            .server
            .to_socket_addrs()
            .map_err(|e| format!("{}: {e}", self.server))?
            .next()
            .ok_or_else(|| format!("{} has no address", self.server))?;
        let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5))
            .map_err(|e| format!("connecting to {}: {e}", self.server))?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let keys = Keys::call(&mut stream, token.trim()).map_err(|e| {
            format!(
                "{} did not prove it has the token in {}, or its server is older than this one: {e}",
                self.server,
                self.token_file.display()
            )
        })?;
        let _ = stream.set_read_timeout(None);
        let sealed = keys.writer(stream.try_clone().map_err(|e| e.to_string())?);
        let mut out = BufWriter::new(sealed);
        let mut reader = BufReader::with_capacity(1 << 20, keys.reader(stream));

        let hello = Message::Hello(Hello {
            version: protocol::VERSION,
        });
        protocol::write(&mut out, &hello)
            .and_then(|()| out.flush())
            .map_err(|e| format!("{} hung up: {e}", self.server))?;
        match protocol::read(&mut reader) {
            Ok(Message::Welcome(welcome)) => Ok((welcome, out, reader)),
            Ok(Message::Error(e)) => Err(format!("{} refused: {}", self.server, e.message)),
            Ok(other) => Err(format!("{} answered hello with {other:?}", self.server)),
            Err(e) => Err(format!("{} hung up: {e}", self.server)),
        }
    }
}

/// The sending half of a connection. Dropping every clone closes it.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Message>,
}

impl Link {
    /// A link to nowhere, for a recording played back: what is sent to it
    /// has no guest to go to.
    pub fn detached() -> Self {
        let (tx, rx) = unbounded::<Message>();
        thread::spawn(move || rx.into_iter().for_each(drop));
        Link { tx }
    }

    #[cfg(test)]
    pub fn for_test(tx: Sender<Message>) -> Self {
        Link { tx }
    }

    pub fn send(&self, message: Message) {
        // A closed connection is noticed by the reader, which reports it.
        let _ = self.tx.send(message);
    }

    /// How many messages wait to be written, for a sender of something
    /// big to keep from holding all of it in memory at once.
    pub fn backlog(&self) -> usize {
        self.tx.len()
    }
}

pub type Reader = BufReader<Opened<TcpStream>>;
pub type Writer = BufWriter<Sealed<TcpStream>>;

/// Connects, says hello, and leaves the sending to a thread.
pub fn connect(target: &Target) -> Result<(Welcome, Link, Reader), String> {
    let (welcome, mut out, reader) = target.dial()?;
    let (tx, rx) = unbounded::<Message>();
    thread::Builder::new()
        .name("send".into())
        .spawn(move || {
            while let Ok(message) = rx.recv() {
                if protocol::write(&mut out, &message).is_err() {
                    return;
                }
                if rx.is_empty() && out.flush().is_err() {
                    return;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok((welcome, Link { tx }, reader))
}
