//! Reading what is in a packet.

use std::io::{self, Read};

use crate::status::Status;

/// What is left of a packet.
#[derive(Clone, Copy, Debug)]
pub struct Packet<'a>(&'a [u8]);

impl<'a> Packet<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// More than sshfs ever sends at once.
    const fn longest() -> usize {
        1 << 20
    }

    /// The next packet's bytes, or none once the other end has hung up.
    ///
    /// # Errors
    /// If the connection breaks inside a packet.
    pub fn next(from: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
        let mut length = [0; 4];
        match from.read_exact(&mut length) {
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            other => other?,
        }
        let length = u32::from_be_bytes(length) as usize;
        if length == 0 || length > Self::longest() {
            return Err(io::Error::other(format!("a packet of {length} bytes")));
        }
        let mut bytes = vec![0; length];
        from.read_exact(&mut bytes)?;
        Ok(Some(bytes))
    }

    fn take<const SIZE: usize>(&mut self) -> Result<[u8; SIZE], Status> {
        let (first, rest) = self.0.split_first_chunk().ok_or(Status::BadMessage)?;
        self.0 = rest;
        Ok(*first)
    }

    pub fn byte(&mut self) -> Result<u8, Status> {
        self.take::<1>().map(|[byte]| byte)
    }

    pub fn number(&mut self) -> Result<u32, Status> {
        self.take().map(u32::from_be_bytes)
    }

    pub fn long(&mut self) -> Result<u64, Status> {
        self.take().map(u64::from_be_bytes)
    }

    /// Bytes after their length: a path, a handle or a file's own.
    pub fn text(&mut self) -> Result<&'a [u8], Status> {
        let length = self.number()? as usize;
        let (text, rest) = self.0.split_at_checked(length).ok_or(Status::BadMessage)?;
        self.0 = rest;
        Ok(text)
    }
}
