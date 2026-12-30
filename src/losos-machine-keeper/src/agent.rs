//! The guest agent: a program in a machine that does what the computer asks,
//! QEMU's `qemu-ga`.

use std::{
    fs, io,
    io::{BufRead, BufReader, Write},
    os::unix::{fs::OpenOptionsExt, net::UnixStream},
    path::Path,
    time::{Duration, Instant},
};

use rustix::fs::{FlockOperation, flock};
use serde_json::{Value, json};

use crate::{Error, Name, Result};

/// The agent of a running machine.
pub struct Agent {
    from: BufReader<UnixStream>,
    to: UnixStream,
    end: Instant,
    /// One at a time may speak to it.
    _turn: fs::File,
}

impl Agent {
    /// The longest answer that is taken from a machine.
    const fn longest() -> usize {
        64 << 20
    }

    /// Has the agent of the machine `name` run `command`, and gives its
    /// answer as the machine wrote it.
    ///
    /// # Errors
    /// The machine does not run, or its agent has not answered in time.
    pub fn ask(name: &Name, command: &str, patience: Duration) -> Result<String> {
        let folder = Path::new("/run/losos-vm").join(name.instance());
        let command: Value = serde_json::from_str(command)
            .map_err(|_| Error::Definition("the agent takes JSON".to_owned()))?;
        let mut agent = Agent::at(&folder, Instant::now() + patience)?;
        agent.greet()?;
        agent.say(&command)?;
        let answer = agent.line()?;
        String::from_utf8(answer).map_err(|_| Error::Silent("its agent wrote no text".to_owned()))
    }

    /// Has the agent of the machine `name` shut it down.
    ///
    /// # Errors
    /// Its agent does not answer.
    pub(crate) fn shut_down(name: &Name) -> Result<()> {
        let folder = Path::new("/run/losos-vm").join(name.instance());
        let mut agent = Agent::at(&folder, Instant::now() + Duration::from_secs(5))?;
        agent.greet()?;
        // Its answer would be that it could not: it gives none when it can.
        agent.say(&json!({ "execute": "guest-shutdown" }))
    }

    /// The agent whose socket is in `folder`.
    pub(crate) fn at(folder: &Path, end: Instant) -> Result<Agent> {
        let silent = |error: io::Error| Agent::silence(&error);
        let turn = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(folder.join("agent.lock"))
            .map_err(silent)?;
        while let Err(error) = flock(&turn, FlockOperation::NonBlockingLockExclusive) {
            if error != rustix::io::Errno::WOULDBLOCK || Instant::now() > end {
                return Err(silent(error.into()));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let to = UnixStream::connect(folder.join("agent.sock")).map_err(silent)?;
        Ok(Agent {
            from: BufReader::new(to.try_clone().map_err(silent)?),
            to,
            end,
            _turn: turn,
        })
    }

    /// Has it start afresh: what a call before this left behind goes, and a
    /// number tells its answer from an older one.
    pub(crate) fn greet(&mut self) -> Result<()> {
        let number = rustix::process::getpid().as_raw_nonzero().get();
        let number = i64::from(number) << 20 | i64::from(Agent::moment());
        // An agent that waits for the end of a broken line gets it here.
        self.write(&[0xff])?;
        self.say(&json!({ "execute": "guest-sync-delimited", "arguments": { "id": number } }))?;
        loop {
            let line = self.line()?;
            let line = line.rsplit(|&byte| byte == 0xff).next().unwrap_or_default();
            let answer: Option<Value> = serde_json::from_slice(line).ok();
            if answer.is_some_and(|answer| answer["return"] == number) {
                return Ok(());
            }
        }
    }

    fn moment() -> u32 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_micros())
    }

    pub(crate) fn say(&mut self, command: &Value) -> Result<()> {
        self.write(format!("{command}\n").as_bytes())
    }

    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.hurry()?;
        self.to
            .write_all(bytes)
            .map_err(|error| Agent::silence(&error))
    }

    /// The next line, without waiting past the end of its time however slowly
    /// the machine writes.
    pub(crate) fn line(&mut self) -> Result<Vec<u8>> {
        let mut line = Vec::new();
        loop {
            self.hurry()?;
            let read = self
                .from
                .fill_buf()
                .map_err(|error| Agent::silence(&error))?;
            if read.is_empty() {
                return Err(Error::Silent("its agent has gone".to_owned()));
            }
            let end = read.iter().position(|&byte| byte == b'\n');
            let taken = end.map_or(read.len(), |end| end + 1);
            line.extend_from_slice(&read[..end.unwrap_or(taken)]);
            self.from.consume(taken);
            if end.is_some() {
                return Ok(line);
            }
            if line.len() > Agent::longest() {
                return Err(Error::Silent("its agent does not stop talking".to_owned()));
            }
        }
    }

    fn hurry(&self) -> Result<()> {
        let left = self.end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Agent::silence(&io::ErrorKind::TimedOut.into()));
        }
        self.to
            .set_read_timeout(Some(left))
            .and_then(|()| self.to.set_write_timeout(Some(left)))
            .map_err(|error| Agent::silence(&error))
    }

    fn silence(error: &io::Error) -> Error {
        // The kernel says of a socket whose time is up that it would block.
        match error.kind() {
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
                Error::Silent("its agent has not answered in time".to_owned())
            }
            _ => Error::Silent(error.to_string()),
        }
    }
}
