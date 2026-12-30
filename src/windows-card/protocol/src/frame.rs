use std::io;
use std::marker::PhantomData;

use crate::kind::Kind;
use crate::parts::{Body, Parts};

/// A message of one direction: a header of its kind and its body's length,
/// then the body.
pub trait Message: Sized {
    fn kind(&self) -> Kind;

    /// Adds the body to `body`.
    fn write(&self, body: &mut Vec<u8>);

    /// # Errors
    /// If the body is not one of this kind, or the kind is not one of this
    /// direction.
    fn read(kind: Kind, body: &[u8]) -> io::Result<Self>;

    /// The whole message, as it is sent.
    fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        Body::new(&mut bytes).u32(self.kind() as u32).u32(0);
        self.write(&mut bytes);
        let size = u32::try_from(bytes.len() - Size::Header as usize).unwrap_or(u32::MAX);
        bytes[4..Size::Header as usize].copy_from_slice(&size.to_le_bytes());
        bytes
    }

    /// The error for a kind of the other direction.
    #[must_use]
    fn wrong(kind: Kind) -> io::Error {
        let text = format!("{kind:?} does not go this way");
        io::Error::new(io::ErrorKind::InvalidData, text)
    }
}

/// The parts of a message whose length is always the same.
#[repr(usize)]
enum Size {
    /// Its kind and its body's length.
    Header = 8,
}

/// Puts whole messages together from what arrives piece by piece.
#[derive(Debug)]
pub struct Frames<M> {
    bytes: Vec<u8>,
    /// How much of `bytes` was given out already.
    taken: usize,
    limit: usize,
    message: PhantomData<M>,
}

impl<M: Message> Frames<M> {
    /// For messages of at most `limit` bytes.
    #[must_use]
    pub const fn new(limit: crate::Limit) -> Self {
        Self {
            bytes: Vec::new(),
            taken: 0,
            limit: limit as usize,
            message: PhantomData,
        }
    }

    pub fn add(&mut self, bytes: &[u8]) {
        self.bytes.drain(..self.taken);
        self.taken = 0;
        self.bytes.extend_from_slice(bytes);
    }

    /// The next whole message, or none until more has arrived.
    ///
    /// # Errors
    /// If what arrived is no message. Nothing after it can be trusted.
    pub fn take(&mut self) -> io::Result<Option<M>> {
        let waiting = &self.bytes[self.taken..];
        if waiting.len() < Size::Header as usize {
            return Ok(None);
        }
        let mut header = Parts::new(waiting);
        let kind = Kind::try_from(header.u32()?)?;
        let size = header.u32()? as usize;
        if size > self.limit {
            let text = format!("{kind:?} with {size} bytes is too long");
            return Err(io::Error::new(io::ErrorKind::InvalidData, text));
        }
        let Some(body) = waiting.get(Size::Header as usize..Size::Header as usize + size) else {
            return Ok(None);
        };
        let message = M::read(kind, body)?;
        self.taken += Size::Header as usize + size;
        Ok(Some(message))
    }
}
