//! The numbers a message is made of, lowest byte first.

use std::io;

/// Takes a message's body apart from its start.
pub struct Parts<'a>(&'a [u8]);

impl<'a> Parts<'a> {
    pub const fn new(body: &'a [u8]) -> Self {
        Self(body)
    }

    pub fn short() -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, "a message is too short")
    }

    pub fn bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let (part, rest) = self.0.split_first_chunk().ok_or_else(Self::short)?;
        self.0 = rest;
        Ok(*part)
    }

    pub fn u32(&mut self) -> io::Result<u32> {
        self.bytes().map(u32::from_le_bytes)
    }

    /// Four bytes that only keep the next number aligned.
    pub fn pad(&mut self) -> io::Result<()> {
        self.u32().map(drop)
    }

    pub fn u64(&mut self) -> io::Result<u64> {
        self.bytes().map(u64::from_le_bytes)
    }

    pub fn rest(self) -> &'a [u8] {
        self.0
    }
}

/// Puts a message's body together.
pub struct Body<'a>(&'a mut Vec<u8>);

impl<'a> Body<'a> {
    pub const fn new(body: &'a mut Vec<u8>) -> Self {
        Self(body)
    }

    pub fn u32(self, number: u32) -> Self {
        self.0.extend(number.to_le_bytes());
        self
    }

    pub fn u64(self, number: u64) -> Self {
        self.0.extend(number.to_le_bytes());
        self
    }

    pub fn bytes(self, bytes: &[u8]) -> Self {
        self.0.extend_from_slice(bytes);
        self
    }
}
