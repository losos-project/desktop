// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! Protocol buffers' wire format, as much of it as Google Play's few
//! messages need.

/// A message being written. A field's number is all the format keeps of it.
#[derive(Default)]
pub struct Message(Vec<u8>);

/// How a field is written, which the lowest three bits of its key say.
enum Kind {
    Number = 0,
    Eight = 1,
    Bytes = 2,
    Four = 5,
}

impl Message {
    pub fn number(mut self, field: u32, value: u64) -> Self {
        self.varint(u64::from(field) << 3 | Kind::Number as u64);
        self.varint(value);
        self
    }

    pub fn bytes(mut self, field: u32, value: impl AsRef<[u8]>) -> Self {
        let value = value.as_ref();
        self.varint(u64::from(field) << 3 | Kind::Bytes as u64);
        self.varint(value.len() as u64);
        self.0.extend_from_slice(value);
        self
    }

    pub fn message(self, field: u32, value: &Self) -> Self {
        self.bytes(field, &value.0)
    }

    pub fn each<'a>(self, field: u32, values: impl Iterator<Item = &'a str>) -> Self {
        values.fold(self, |message, value| message.bytes(field, value))
    }

    pub fn done(self) -> Vec<u8> {
        self.0
    }

    fn varint(&mut self, mut value: u64) {
        while value > 0x7f {
            self.0.push(value.to_le_bytes()[0] | 0x80);
            value >>= 7;
        }
        self.0.push(value.to_le_bytes()[0]);
    }
}

/// A message that was received, read as far as its fields are asked for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fields<'a>(&'a [u8]);

enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

impl<'a> Fields<'a> {
    pub fn of(message: &'a [u8]) -> Self {
        Self(message)
    }

    /// The last such field, as the format has it.
    pub fn number(self, field: u32) -> Option<u64> {
        self.values(field).fold(None, |last, value| match value {
            Value::Number(number) => Some(number),
            Value::Bytes(_) => last,
        })
    }

    pub fn all(self, field: u32) -> impl Iterator<Item = Fields<'a>> {
        self.values(field).filter_map(|value| match value {
            Value::Bytes(bytes) => Some(Fields(bytes)),
            Value::Number(_) => None,
        })
    }

    /// The message at the end of a path of fields.
    pub fn at(self, path: &[u32]) -> Option<Fields<'a>> {
        path.iter()
            .try_fold(self, |message, field| message.all(*field).last())
    }

    pub fn text(self, field: u32) -> Option<&'a str> {
        std::str::from_utf8(self.all(field).last()?.0).ok()
    }

    fn values(self, field: u32) -> impl Iterator<Item = Value<'a>> {
        let mut rest = self.0;
        std::iter::from_fn(move || Self::next(&mut rest))
            .filter_map(move |(number, value)| (number == field).then_some(value))
    }

    /// The next field, or nothing at the end and where the bytes are not a
    /// message.
    fn next(rest: &mut &'a [u8]) -> Option<(u32, Value<'a>)> {
        let key = Self::varint(rest)?;
        let field = u32::try_from(key >> 3).ok()?;
        let kind = key & 7;
        let value = if kind == Kind::Number as u64 {
            Value::Number(Self::varint(rest)?)
        } else if kind == Kind::Eight as u64 {
            let (bytes, after) = rest.split_first_chunk::<8>()?;
            *rest = after;
            Value::Number(u64::from_le_bytes(*bytes))
        } else if kind == Kind::Four as u64 {
            let (bytes, after) = rest.split_first_chunk::<4>()?;
            *rest = after;
            Value::Number(u32::from_le_bytes(*bytes).into())
        } else if kind == Kind::Bytes as u64 {
            let length = usize::try_from(Self::varint(rest)?).ok()?;
            let (bytes, after) = rest.split_at_checked(length)?;
            *rest = after;
            Value::Bytes(bytes)
        } else {
            return None;
        };
        Some((field, value))
    }

    fn varint(rest: &mut &'a [u8]) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let (byte, after) = rest.split_first()?;
            *rest = after;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
}
