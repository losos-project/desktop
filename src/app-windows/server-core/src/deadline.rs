//! Reading with an end to wait for.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// A socket that is read from until a time, in all, however slowly its
/// peer sends: each read waits only for what is left. Once the time is
/// lifted, it waits as long as it takes.
pub struct Within<'a> {
    stream: &'a TcpStream,
    until: Option<Instant>,
}

impl<'a> Within<'a> {
    pub fn new(stream: &'a TcpStream, time: Duration) -> Self {
        Self {
            stream,
            until: Some(Instant::now() + time),
        }
    }

    /// Lets reads wait for as long as they take from here on.
    pub fn lift(&mut self) -> io::Result<()> {
        self.until = None;
        self.stream.set_read_timeout(None)
    }
}

impl Read for Within<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(until) = self.until {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.stream.set_read_timeout(Some(left))?;
        }
        self.stream.read(buf)
    }
}

impl Write for Within<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.stream.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}
