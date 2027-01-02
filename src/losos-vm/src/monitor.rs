//! QEMU's monitor protocol, QMP: a JSON object a line, each command answered
//! with `return` or `error`, and events in between.

use std::{
    io::{self, BufRead, BufReader, ErrorKind, IoSlice, Write},
    mem::MaybeUninit,
    os::{fd::BorrowedFd, unix::net::UnixStream},
    path::Path,
    time::{Duration, Instant},
};

use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
use serde_json::{Value, json};

use crate::{Error, Result};

/// A machine's monitor.
#[derive(Debug)]
pub struct Monitor {
    from: BufReader<UnixStream>,
    to: UnixStream,
    /// Events that came while a command waited for its answer.
    events: Vec<Value>,
}

impl Monitor {
    /// The monitor that listens at `socket`.
    ///
    /// # Errors
    /// Nothing listens there, or it is not a QEMU.
    pub fn at(socket: &Path) -> Result<Monitor> {
        let to = UnixStream::connect(socket)?;
        to.set_read_timeout(Some(Duration::from_secs(30)))?;
        to.set_write_timeout(Some(Duration::from_secs(30)))?;
        let mut monitor = Monitor {
            from: BufReader::new(to.try_clone()?),
            to,
            events: Vec::new(),
        };
        // It says which QEMU it is first, and takes commands once greeted.
        monitor.read()?;
        monitor.run("qmp_capabilities", &json!({}))?;
        Ok(monitor)
    }

    /// Runs `command`, and gives what it returns.
    ///
    /// # Errors
    /// QEMU refuses, or stops answering.
    pub fn run(&mut self, command: &str, arguments: &Value) -> Result<Value> {
        let line = Monitor::line(command, arguments);
        self.to.write_all(line.as_bytes())?;
        self.answer()
    }

    /// Runs `command` and hands QEMU the open file `fd` with it.
    ///
    /// # Errors
    /// As [`Monitor::run`].
    pub fn run_with(&mut self, command: &str, arguments: &Value, fd: BorrowedFd) -> Result<Value> {
        let line = Monitor::line(command, arguments);
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        let fds = [fd];
        control.push(SendAncillaryMessage::ScmRights(&fds));
        let sent = sendmsg(
            &self.to,
            &[IoSlice::new(line.as_bytes())],
            &mut control,
            SendFlags::NOSIGNAL,
        )
        .map_err(io::Error::from)?;
        self.to.write_all(&line.as_bytes()[sent..])?;
        self.answer()
    }

    /// Waits for QEMU to say that `event` happened to the device `id`.
    /// False when it has not within `patience`.
    ///
    /// # Errors
    /// QEMU stops answering.
    pub fn happens(&mut self, event: &str, id: &str, patience: Duration) -> Result<bool> {
        let end = Instant::now() + patience;
        loop {
            let seen = self
                .events
                .iter()
                .any(|said| said["event"] == event && said["data"]["device"] == id);
            if seen {
                return Ok(true);
            }
            if !self.listen(end)? {
                return Ok(false);
            }
        }
    }

    /// Presses the machine's power button until its QEMU has ended, up to ten
    /// times: one that still boots misses it. False if not within `patience`.
    ///
    /// # Errors
    /// QEMU refuses.
    pub fn power_down(mut self, patience: Duration) -> Result<bool> {
        for _ in 0..10 {
            match self.run("system_powerdown", &json!({})) {
                // It ended since it was last looked at.
                Err(Error::Monitor(error)) if !Monitor::late(&error) => return Ok(true),
                pressed => pressed?,
            };
            if self.ends(patience / 10)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Waits until its QEMU has ended. False when it has not within
    /// `patience`.
    ///
    /// # Errors
    /// The monitor is not readable.
    pub fn ends(&mut self, patience: Duration) -> Result<bool> {
        let end = Instant::now() + patience;
        loop {
            match self.listen(end) {
                Ok(true) => {}
                Ok(false) => return Ok(false),
                // Its socket is gone with it.
                Err(Error::Monitor(_)) => return Ok(true),
                Err(error) => return Err(error),
            }
        }
    }

    fn line(command: &str, arguments: &Value) -> String {
        format!(
            "{}\n",
            json!({ "execute": command, "arguments": arguments })
        )
    }

    /// Keeps the next event, false when none came before `end`.
    fn listen(&mut self, end: Instant) -> Result<bool> {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(false);
        }
        self.to.set_read_timeout(Some(left))?;
        let said = self.read();
        self.to.set_read_timeout(Some(Duration::from_secs(30)))?;
        match said {
            Ok(event) => {
                self.events.push(event);
                Ok(true)
            }
            Err(Error::Monitor(error)) if Monitor::late(&error) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Whether it only took too long to say something.
    fn late(error: &io::Error) -> bool {
        matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
    }

    fn answer(&mut self) -> Result<Value> {
        loop {
            let mut said = self.read()?;
            if let Some(answer) = said.get_mut("return") {
                return Ok(answer.take());
            }
            if let Some(error) = said.get("error") {
                let text = |key: &str| error[key].as_str().unwrap_or_default().to_owned();
                return Err(Error::Refused {
                    class: text("class"),
                    description: text("desc"),
                });
            }
            self.events.push(said);
        }
    }

    fn read(&mut self) -> Result<Value> {
        let mut line = String::new();
        if self.from.read_line(&mut line)? == 0 {
            return Err(io::Error::from(ErrorKind::UnexpectedEof).into());
        }
        Ok(serde_json::from_str(&line)?)
    }
}
