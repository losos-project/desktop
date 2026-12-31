//! Writing a packet.

use std::io::{self, Write};

use crate::codes::Answer;

/// A packet that is being put together.
#[derive(Clone, Debug)]
pub struct Reply(Vec<u8>);

impl Reply {
    /// A packet of a type, which starts with four bytes for its length.
    pub fn of(kind: u8) -> Self {
        Self(vec![0, 0, 0, 0, kind])
    }

    pub fn answer(kind: Answer, id: u32) -> Self {
        Self::of(kind as u8).number(id)
    }

    pub fn number(mut self, number: u32) -> Self {
        self.0.extend_from_slice(&number.to_be_bytes());
        self
    }

    pub fn long(mut self, number: u64) -> Self {
        self.0.extend_from_slice(&number.to_be_bytes());
        self
    }

    pub fn text(self, text: &[u8]) -> Self {
        // No packet is near 4 GB, as the ones that ask are small.
        let mut with = self.number(u32::try_from(text.len()).unwrap_or(u32::MAX));
        with.0.extend_from_slice(text);
        with
    }

    /// # Errors
    /// If the other end is gone.
    pub fn send(mut self, to: &mut impl Write) -> io::Result<()> {
        let length = u32::try_from(self.0.len() - 4).unwrap_or(u32::MAX);
        self.0[..4].copy_from_slice(&length.to_be_bytes());
        to.write_all(&self.0)
    }
}
