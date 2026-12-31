//! LosOS's end of the connection, without a desktop to show windows on.

use std::{
    io::{BufReader, BufWriter, Write as _},
    net::{SocketAddr, TcpStream},
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    thread,
    time::Duration,
};

use app_trial::Failure;
use app_windows_protocol::{
    self as protocol, AppInfo, Hello, Message,
    secure::{Keys, Sealed},
};

pub struct Client {
    write: BufWriter<Sealed<TcpStream>>,
    read: Receiver<Message>,
}

impl Client {
    /// Connects and is let in.
    pub fn connect(address: SocketAddr, token: &str) -> Result<Self, Failure> {
        let mut stream = TcpStream::connect(address)?;
        let keys = Keys::call(&mut stream, token)?;
        let write = BufWriter::new(keys.writer(stream.try_clone()?));
        let (tell, read) = channel();
        // A timeout on the socket would lose the part of a message that came.
        thread::spawn(move || {
            let mut stream = BufReader::new(keys.reader(stream));
            while let Ok(message) = protocol::read(&mut stream) {
                if tell.send(message).is_err() {
                    break;
                }
            }
        });
        let mut client = Self { write, read };
        client.send(&Message::Hello(Hello {
            version: protocol::VERSION,
        }))?;
        let welcome = client.wait_for(|message| match message {
            Message::Welcome(welcome) => Some(Ok(welcome)),
            Message::Error(error) => Some(Err(error.message)),
            _ => None,
        })??;
        if !welcome.missing.is_empty() {
            return Err(format!("the server lacks {}", welcome.missing.join(", ")).into());
        }
        Ok(client)
    }

    pub fn send(&mut self, message: &Message) -> Result<(), Failure> {
        protocol::write(&mut self.write, message)?;
        Ok(self.write.flush()?)
    }

    /// The next message, or none if nothing came for a moment.
    pub fn next(&self) -> Result<Option<Message>, Failure> {
        match self.read.recv_timeout(Duration::from_millis(500)) {
            Ok(message) => Ok(Some(message)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err("the server hung up".into()),
        }
    }

    pub fn apps(&mut self) -> Result<Vec<AppInfo>, Failure> {
        self.send(&Message::ListApps)?;
        self.wait_for(|message| match message {
            Message::Apps(apps) => Some(apps),
            _ => None,
        })
    }

    /// Reading the apps takes Windows a while.
    fn wait_for<T>(&self, wanted: impl Fn(Message) -> Option<T>) -> Result<T, Failure> {
        for _ in 0..240 {
            if let Some(answer) = self.next()?.and_then(&wanted) {
                return Ok(answer);
            }
        }
        Err("the server doesn't answer".into())
    }
}
