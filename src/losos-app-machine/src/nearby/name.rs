//! Names as DNS has them.

use std::fmt;

/// The parts of a name, `_losos`, `_tcp` and `local`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name(Vec<Vec<u8>>);

impl Name {
    /// The name at `at` in `packet`, and where what follows it begins.
    pub fn read(packet: &[u8], mut at: usize) -> Option<(Self, usize)> {
        let (mut parts, mut length, mut jumps) = (Vec::new(), 0, 0);
        let mut after = None;
        loop {
            let size = usize::from(*packet.get(at)?);
            match size {
                0 => return Some((Self(parts), after.unwrap_or(at + 1))),
                1..64 => {
                    let part = packet.get(at + 1..=at + size)?;
                    length += size + 1;
                    parts.push(part.to_vec());
                    at += size + 1;
                }
                // The rest of the name is elsewhere in the packet.
                192.. => {
                    let low = usize::from(*packet.get(at + 1)?);
                    after.get_or_insert(at + 2);
                    jumps += 1;
                    at = (size & 0x3f) << 8 | low;
                }
                _ => return None,
            }
            // No name is longer, and only a bad one jumps so often.
            if length >= 255 || jumps > 16 {
                return None;
            }
        }
    }

    pub fn write(&self, packet: &mut Vec<u8>) {
        for part in &self.0 {
            packet.push(u8::try_from(part.len()).unwrap_or_default());
            packet.extend_from_slice(part);
        }
        packet.push(0);
    }

    /// Whether it is one of the local network's: `mattbox.local`.
    pub fn is_near(&self) -> bool {
        self.0.len() > 1 && self.ends(&["local"])
    }

    /// Whether it is a kind of service there: `_losos._tcp.local`. The list
    /// of all kinds is left out, for an app knows what it looks for.
    pub fn is_service(&self) -> bool {
        let [first, .., _, _] = self.0.as_slice() else {
            return false;
        };
        first.starts_with(b"_") && self.is_transport() && !self.ends(&["_dns-sd", "_udp", "local"])
    }

    /// Whether it is one service: `mattbox._losos._tcp.local`.
    pub fn is_instance(&self) -> bool {
        self.0.len() > 3 && self.is_transport()
    }

    fn is_transport(&self) -> bool {
        self.ends(&["_tcp", "local"]) || self.ends(&["_udp", "local"])
    }

    fn ends(&self, with: &[&str]) -> bool {
        let start = self.0.len().checked_sub(with.len());
        let end = start.and_then(|start| self.0.get(start..));
        end.is_some_and(|end| {
            let mut both = end.iter().zip(with);
            both.all(|(part, with)| part.eq_ignore_ascii_case(with.as_bytes()))
        })
    }
}

/// As resolved takes it, where a dot or a backslash in a part has a
/// backslash before it, and what is no text has its number.
impl fmt::Display for Name {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, part) in self.0.iter().enumerate() {
            if index > 0 {
                to.write_str(".")?;
            }
            for &byte in part {
                match byte {
                    b'.' | b'\\' => write!(to, "\\{}", char::from(byte))?,
                    b'!'..=b'~' => write!(to, "{}", char::from(byte))?,
                    _ => write!(to, "\\{byte:03}")?,
                }
            }
        }
        Ok(())
    }
}
