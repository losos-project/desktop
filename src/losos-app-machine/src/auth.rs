//! The start of a D-Bus connection, where the two ends agree on whether
//! they can pass each other open files.

use std::io::{ErrorKind, Read, Result};
use std::sync::atomic::{AtomicBool, Ordering};

/// Answers an app's offer to pass open files in the bus's place. The bus is
/// asked something it does not know, because nothing can carry an open file
/// out of a machine, and its `ERROR` becomes the agreement the app expects.
/// `losos-app-machine` then answers every message that has a file.
#[derive(Debug, Default)]
pub struct Auth {
    offered: AtomicBool,
}

/// The lines this looks for, and those it has for them.
#[derive(Clone, Copy)]
enum Line {
    Begin,
    PassFiles,
    PassNothing,
    PassingFiles,
}

impl Line {
    const fn text(self) -> &'static [u8] {
        match self {
            Self::Begin => b"BEGIN\r\n",
            Self::PassFiles => b"NEGOTIATE_UNIX_FD\r\n",
            Self::PassNothing => b"NEGOTIATE_NOTHING\r\n",
            Self::PassingFiles => b"AGREE_UNIX_FD\r\n",
        }
    }

    /// The first line of all follows a zero byte.
    fn is(self, line: &[u8]) -> bool {
        line.strip_prefix(&[0]).unwrap_or(line) == self.text()
    }
}

impl Auth {
    /// The longest line the reference bus takes.
    const LONGEST: usize = 16 * 1024;

    /// The line that starts with `first`, to its end and with it.
    pub fn line(first: u8, from: &mut impl Read) -> Result<Vec<u8>> {
        let mut line = vec![first];
        let mut byte = [0];
        while !line.ends_with(b"\r\n") {
            if line.len() == Self::LONGEST {
                return Err(ErrorKind::InvalidData.into());
            }
            from.read_exact(&mut byte)?;
            line.extend(byte);
        }
        Ok(line)
    }

    /// Whether messages follow `line` of the app's.
    pub fn ends(line: &[u8]) -> bool {
        Line::Begin.is(line)
    }

    /// What to tell the bus for `line` of the app's.
    pub fn for_bus(&self, line: Vec<u8>) -> Vec<u8> {
        if Line::PassFiles.is(&line) {
            self.offered.store(true, Ordering::Release);
            return Line::PassNothing.text().to_vec();
        }
        line
    }

    /// What to tell the app for `line` of the bus's.
    pub fn for_app(&self, line: Vec<u8>) -> Vec<u8> {
        if line.starts_with(b"ERROR") && self.offered.swap(false, Ordering::AcqRel) {
            return Line::PassingFiles.text().to_vec();
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_offer_is_answered_for_the_bus() {
        let auth = Auth::default();
        let hello = b"\0AUTH EXTERNAL 3630\r\n".to_vec();
        assert_eq!(auth.for_bus(hello.clone()), hello);
        assert_eq!(auth.for_app(b"ERROR\r\n".to_vec()), b"ERROR\r\n");
        let offer = b"NEGOTIATE_UNIX_FD\r\n".to_vec();
        assert_eq!(auth.for_bus(offer), b"NEGOTIATE_NOTHING\r\n");
        assert_eq!(auth.for_app(b"OK 12\r\n".to_vec()), b"OK 12\r\n");
        let unknown = b"ERROR \"Unknown command\"\r\n".to_vec();
        assert_eq!(auth.for_app(unknown), b"AGREE_UNIX_FD\r\n");
        assert!(Auth::ends(b"BEGIN\r\n") && !Auth::ends(&hello));
    }

    #[test]
    fn a_line_ends_where_messages_start() {
        let mut from = b"EGIN\r\nl\x01".as_slice();
        assert_eq!(Auth::line(b'B', &mut from).unwrap(), b"BEGIN\r\n");
        assert_eq!(from, b"l\x01");
        assert!(Auth::line(0, &mut [b'A'; 16_384].as_slice()).is_err());
    }
}
