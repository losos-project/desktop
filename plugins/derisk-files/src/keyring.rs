//! The keys in a keyring file, a row of `OpenPGP` packets (RFC 9580, 4).
//!
//! `GnuPG` adds packets of its own when it imports a key, so a remote's keyring
//! is never byte for byte the file that the key came in. The packets with the
//! public keys are the same.

/// A keyring file's bytes.
pub struct Keyring<'bytes> {
    bytes: &'bytes [u8],
}

/// One packet: its kind and what is in it.
struct Packet<'bytes> {
    tag: u8,
    body: &'bytes [u8],
}

impl<'bytes> Keyring<'bytes> {
    /// Reads the file's bytes.
    #[must_use]
    pub fn of(bytes: &'bytes [u8]) -> Self {
        Keyring { bytes }
    }

    /// The only public key in the file, as its packet has it. `None` if there
    /// are more or none, or if this is no row of packets.
    #[must_use]
    pub fn only_key(&self) -> Option<&'bytes [u8]> {
        let mut rest = self.bytes;
        let mut key = None;
        while !rest.is_empty() {
            let (packet, after) = Packet::first_of(rest)?;
            if packet.tag == 6 && key.replace(packet.body).is_some() {
                return None;
            }
            rest = after;
        }
        key
    }
}

impl<'bytes> Packet<'bytes> {
    /// The packet that `bytes` start with, and what follows it. A packet of
    /// unknown length, which no key has, is none.
    fn first_of(bytes: &'bytes [u8]) -> Option<(Self, &'bytes [u8])> {
        let (&head, rest) = bytes.split_first()?;
        if head & 0x80 == 0 {
            return None;
        }
        let (tag, (length, rest)) = if head & 0x40 == 0 {
            (head >> 2 & 0x0f, Self::old_length(head & 3, rest)?)
        } else {
            (head & 0x3f, Self::new_length(rest)?)
        };
        let (body, after) = rest.split_at_checked(length)?;
        Some((Packet { tag, body }, after))
    }

    fn old_length(kind: u8, rest: &'bytes [u8]) -> Option<(usize, &'bytes [u8])> {
        match kind {
            0 => Self::number(rest, 1),
            1 => Self::number(rest, 2),
            2 => Self::number(rest, 4),
            _ => None,
        }
    }

    fn new_length(rest: &'bytes [u8]) -> Option<(usize, &'bytes [u8])> {
        match *rest {
            [short @ 0..=191, ..] => Some((usize::from(short), &rest[1..])),
            [high @ 192..=223, low, ..] => Some((
                (usize::from(high) - 192) * 256 + usize::from(low) + 192,
                &rest[2..],
            )),
            [255, ..] => Self::number(&rest[1..], 4),
            _ => None,
        }
    }

    /// A number of `width` bytes, the highest first.
    fn number(bytes: &'bytes [u8], width: usize) -> Option<(usize, &'bytes [u8])> {
        let (digits, rest) = bytes.split_at_checked(width)?;
        let value = digits
            .iter()
            .fold(0, |value, &digit| value << 8 | usize::from(digit));
        Some((value, rest))
    }
}
