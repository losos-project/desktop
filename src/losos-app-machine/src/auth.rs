//! The start of a D-Bus connection, where the two ends agree on whether
//! they can pass each other open files.

/// Reads what an app says before `BEGIN` and turns its offer to pass open
/// files into a command no bus knows, which the bus answers with `ERROR`.
/// Nothing can carry an open file out of a machine, and an app that was told
/// so asks another way, where one that was not would lose its connection.
#[derive(Debug, Default)]
pub struct Auth {
    line: Vec<u8>,
    begun: bool,
}

/// The two lines this looks for.
#[derive(Clone, Copy)]
enum Line {
    Begin,
    PassFiles,
}

impl Line {
    const fn text(self) -> &'static [u8] {
        match self {
            Self::Begin => b"BEGIN\r\n",
            Self::PassFiles => b"NEGOTIATE_UNIX_FD\r\n",
        }
    }

    /// The first line of all follows a zero byte.
    fn is(self, line: &[u8]) -> bool {
        line.strip_prefix(&[0]).unwrap_or(line) == self.text()
    }
}

impl Auth {
    /// What to send on for `bytes` from the app.
    pub fn pass(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len());
        for (at, &byte) in bytes.iter().enumerate() {
            if self.begun {
                out.extend_from_slice(&bytes[at..]);
                break;
            }
            self.line.push(byte);
            if self.line.ends_with(b"\r\n") {
                self.begun = Line::Begin.is(&self.line);
                if Line::PassFiles.is(&self.line) {
                    out.extend_from_slice(b"NEGOTIATE_NOTHING\r\n");
                } else {
                    out.extend_from_slice(&self.line);
                }
                self.line.clear();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offer_goes_and_the_rest_stays() {
        let mut auth = Auth::default();
        let sent =
            b"\0AUTH EXTERNAL 3630\r\nNEGOTIATE_UNIX_FD\r\nBEGIN\r\nl\x01NEGOTIATE_UNIX_FD\r\n";
        // As it may come: in pieces that end anywhere.
        let passed: Vec<u8> = sent.chunks(5).flat_map(|part| auth.pass(part)).collect();
        assert_eq!(
            passed,
            b"\0AUTH EXTERNAL 3630\r\nNEGOTIATE_NOTHING\r\nBEGIN\r\nl\x01NEGOTIATE_UNIX_FD\r\n"
        );
    }

    #[test]
    fn a_message_is_passed_at_once() {
        let mut auth = Auth::default();
        auth.pass(b"\0AUTH EXTERNAL\r\nBEGIN\r\n");
        assert_eq!(auth.pass(b"l\x01"), b"l\x01");
    }
}
