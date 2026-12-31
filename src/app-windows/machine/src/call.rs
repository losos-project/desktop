//! A connection to the machine's app server.

use std::{
    fs::File,
    io::{self, BufRead as _, BufReader, Read as _, Write as _},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};

use app_windows_protocol::{
    self as protocol, AppInfo, FILE_PIECE, FileData, FileRef, FileStart, Launch, Message,
};

use crate::{Machine, Port};

/// A connection.
#[derive(Debug)]
pub struct Call {
    stream: BufReader<UnixStream>,
    /// What people call the machine.
    name: String,
}

impl Call {
    /// How long a machine that is up takes to answer, at most.
    const fn knock() -> Duration {
        Duration::from_millis(1500)
    }

    /// And to list its apps, which it reads from its disk.
    const fn patience() -> Duration {
        Duration::from_secs(20)
    }

    /// Connects. vhost-device-vsock is asked for the port in a line of text,
    /// and says OK once the machine has answered.
    ///
    /// # Errors
    /// If the machine is off, or its app server is not up yet.
    pub fn to(machine: &Machine) -> io::Result<Self> {
        let mut stream = UnixStream::connect(machine.door())?;
        stream.set_read_timeout(Some(Self::knock()))?;
        writeln!(stream, "CONNECT {}", Port::Apps.number())?;
        let mut stream = BufReader::new(stream);
        let mut line = String::new();
        stream.by_ref().take(64).read_line(&mut line)?;
        let name = machine.name().to_owned();
        if !line.starts_with("OK ") {
            return Err(io::Error::other(format!("{name}'s app server is not up")));
        }
        Ok(Self { stream, name })
    }

    /// The machine's apps.
    ///
    /// # Errors
    /// If the connection ends, or the answer is something else.
    pub fn apps(&mut self) -> io::Result<Vec<AppInfo>> {
        self.wait_at_most(Some(Self::patience()))?;
        self.send(&Message::ListApps)?;
        match protocol::read(&mut self.stream)? {
            Message::Apps(apps) => Ok(apps),
            other => Err(self.unexpected(other)),
        }
    }

    /// Starts an app, with a file of the machine's if there is one, that shows
    /// its windows at `port` here. Waits until the machine hangs up after it.
    ///
    /// # Errors
    /// If the machine could not start it, and says why.
    pub fn run(mut self, id: &str, file: Option<&str>, port: u32) -> io::Result<()> {
        let launch = Launch::new(id, file).with_windows_at(port);
        self.send(&Message::Launch(launch))?;
        self.wait_at_most(None)?;
        match protocol::read(&mut self.stream) {
            Ok(message) => Err(self.unexpected(message)),
            Err(_) => Ok(()),
        }
    }

    /// Turns this into a connection to the machine's files, which speaks SFTP.
    ///
    /// # Errors
    /// If the machine has gone.
    pub fn files(mut self) -> io::Result<UnixStream> {
        self.send(&Message::Files)?;
        self.wait_at_most(None)?;
        // The machine says nothing before it is asked something.
        Ok(self.stream.into_inner())
    }

    /// Hands over a package, and waits until the machine has installed it.
    ///
    /// # Errors
    /// If the file cannot be read, or the machine did not install it, and
    /// says why.
    pub fn install(&mut self, package: &Path) -> io::Result<()> {
        let sent = self.hand_over(package);
        self.wait_at_most(None)?;
        // A machine that hung up half way has said why.
        match (protocol::read(&mut self.stream), sent) {
            (Ok(Message::FileSaved(saved)), Ok(())) if saved.opened => Ok(()),
            (Ok(message), _) => Err(self.unexpected(message)),
            (Err(_), Err(why)) | (Err(why), Ok(())) => Err(why),
        }
    }

    fn hand_over(&mut self, package: &Path) -> io::Result<()> {
        let file = 1;
        let mut input = File::open(package)?;
        let size = input.metadata()?.len();
        let name = package.file_name().unwrap_or_default().to_string_lossy();
        self.send(&Message::FileStart(FileStart {
            file,
            name: name.into_owned(),
            size,
            open: true,
        }))?;
        let mut left = size;
        while left > 0 {
            let length = usize::try_from(left).unwrap_or(FILE_PIECE).min(FILE_PIECE);
            let mut data = vec![0; length];
            input.read_exact(&mut data)?;
            left -= length as u64;
            self.send(&Message::FileData(FileData { file, data }))?;
        }
        self.send(&Message::FileEnd(FileRef { file }))
    }

    fn wait_at_most(&self, patience: Option<Duration>) -> io::Result<()> {
        self.stream.get_ref().set_read_timeout(patience)
    }

    fn send(&mut self, message: &Message) -> io::Result<()> {
        protocol::write(self.stream.get_mut(), message)
    }

    fn unexpected(&self, message: Message) -> io::Error {
        match message {
            Message::Error(error) => io::Error::other(error.message),
            other => io::Error::other(format!("{} answered with {other:?}", self.name)),
        }
    }
}
