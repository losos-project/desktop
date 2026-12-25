//! D-Bus messages, as they pass through a machine.

use std::io::{Error, ErrorKind, Read, Result};

use zbus::message::Header;
use zbus::zvariant::Endian;
use zbus::zvariant::serialized::{Context, Data};

/// One whole message.
#[derive(Debug)]
pub struct Message {
    data: Data<'static, 'static>,
    /// Where the body starts.
    body: usize,
}

impl Message {
    /// The part of a header that says how long the rest is.
    const START: usize = 16;
    /// The specification's limit.
    const LONGEST: usize = 128 * 1024 * 1024;

    /// The byte order a message says it has by its first byte. No line of
    /// what comes before the messages starts with either.
    pub const fn endian(first: u8) -> Option<Endian> {
        match first {
            b'l' => Some(Endian::Little),
            b'B' => Some(Endian::Big),
            _ => None,
        }
    }

    /// The message that starts with `first`, and nothing after it.
    pub fn read(first: u8, from: &mut impl Read) -> Result<Self> {
        let endian = Self::endian(first).ok_or(ErrorKind::InvalidData)?;
        let mut start = [first; Self::START];
        from.read_exact(&mut start[1..])?;
        let number = |at: usize| {
            let bytes = [start[at], start[at + 1], start[at + 2], start[at + 3]];
            usize::try_from(match endian {
                Endian::Little => u32::from_le_bytes(bytes),
                Endian::Big => u32::from_be_bytes(bytes),
            })
            .map_err(Error::other)
        };
        let (body_length, fields) = (number(4)?, number(12)?);
        let body = Self::START.saturating_add(fields).next_multiple_of(8);
        let length = body.saturating_add(body_length);
        if length > Self::LONGEST {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut bytes = start.to_vec();
        let rest = length - Self::START;
        if from.take(rest as u64).read_to_end(&mut bytes)? < rest {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        let data = Data::new(bytes, Context::new_dbus(endian, 0));
        Ok(Self { data, body })
    }

    pub fn header(&self) -> zbus::Result<Header<'_>> {
        Ok(self.data.deserialize()?.0)
    }

    /// What to read the arguments from.
    pub fn body(&self) -> Data<'static, 'static> {
        self.data.slice(self.body..)
    }

    /// All of it, as it came.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_read_to_its_end() {
        for endian in [Endian::Little, Endian::Big] {
            let sent = zbus::Message::signal("/a", "b.c", "Dee")
                .unwrap()
                .endian(endian)
                .build(&("text", 7_u32))
                .unwrap();
            let mut stream = sent.data().to_vec();
            stream.extend(b"next");
            let mut from = stream.as_slice();
            let first = from[0];
            from = &from[1..];
            let message = Message::read(first, &mut from).unwrap();
            assert_eq!(from, b"next");
            assert_eq!(message.bytes(), &**sent.data());
            assert_eq!(message.header().unwrap().member().unwrap(), "Dee");
            let body = message.body();
            let (body, _) = body.deserialize::<(&str, u32)>().unwrap();
            assert_eq!(body, ("text", 7));
        }
    }

    #[test]
    fn a_length_no_message_has_is_refused() {
        let long = [0xff_u8; 32];
        assert!(Message::read(b'l', &mut long.as_slice()).is_err());
        assert!(Message::read(b'x', &mut long.as_slice()).is_err());
        assert!(Message::read(b'l', &mut [0_u8; 3].as_slice()).is_err());
    }
}
