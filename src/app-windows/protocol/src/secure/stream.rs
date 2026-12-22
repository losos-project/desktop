//! The two halves of a connection once it has its keys.

use std::io::{self, Read, Write};

use super::{broken, Keys, TAG};

/// The longest record Noise has.
const RECORD: usize = 65535;

/// The reading half. A read that times out loses nothing: the next one
/// goes on where it stopped.
pub struct Opened<R> {
    keys: Keys,
    inner: R,
    nonce: u64,
    /// The record being read, its length in front, and how much is there.
    record: Vec<u8>,
    have: usize,
    /// What the last one held, and how much of that was handed out.
    clear: Vec<u8>,
    taken: usize,
}

impl<R> Opened<R> {
    pub(super) fn new(keys: Keys, inner: R) -> Self {
        Self {
            keys,
            inner,
            nonce: 0,
            record: vec![0; 2 + RECORD],
            have: 0,
            clear: Vec::new(),
            taken: 0,
        }
    }

    /// The stream it reads from.
    pub fn get_ref(&self) -> &R {
        &self.inner
    }

    /// The stream it reads from.
    pub fn get_mut(&mut self) -> &mut R {
        &mut self.inner
    }
}

impl<R: Read> Opened<R> {
    /// Reads until `want` bytes of the record are there; false at an end
    /// of the stream that is between two records.
    fn fill(&mut self, want: usize) -> io::Result<bool> {
        while self.have < want {
            match self.inner.read(&mut self.record[self.have..want]) {
                Ok(0) if self.have == 0 => return Ok(false),
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.have += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    }

    /// Opens the next record; false at the end.
    fn next(&mut self) -> io::Result<bool> {
        if !self.fill(2)? {
            return Ok(false);
        }
        let end = 2 + usize::from(u16::from_le_bytes([self.record[0], self.record[1]]));
        self.fill(end)?;
        self.clear.resize(RECORD, 0);
        let length = self
            .keys
            .0
            .read_message(self.nonce, &self.record[2..end], &mut self.clear)
            .map_err(broken)?;
        self.clear.truncate(length);
        self.nonce += 1;
        self.have = 0;
        self.taken = 0;
        Ok(true)
    }
}

impl<R: Read> Read for Opened<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.taken == self.clear.len() {
            if buf.is_empty() || !self.next()? {
                return Ok(0);
            }
        }
        let n = (&self.clear[self.taken..]).read(buf)?;
        self.taken += n;
        Ok(n)
    }
}

/// The writing half. Every write is a record, so it belongs under a
/// `BufWriter`.
pub struct Sealed<W> {
    keys: Keys,
    inner: W,
    nonce: u64,
    record: Vec<u8>,
}

impl<W> Sealed<W> {
    pub(super) fn new(keys: Keys, inner: W) -> Self {
        Self {
            keys,
            inner,
            nonce: 0,
            record: vec![0; 2 + RECORD],
        }
    }
}

impl<W: Write> Write for Sealed<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let part = &buf[..buf.len().min(RECORD - TAG)];
        if part.is_empty() {
            return Ok(0);
        }
        let length = self
            .keys
            .0
            .write_message(self.nonce, part, &mut self.record[2..])
            .map_err(broken)?;
        self.nonce += 1;
        let prefix = u16::try_from(length).map_err(broken)?;
        self.record[..2].copy_from_slice(&prefix.to_le_bytes());
        self.inner.write_all(&self.record[..2 + length])?;
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
