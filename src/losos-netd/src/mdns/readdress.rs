//! The host's own address in what it says over mDNS. The networks can't reach
//! that one, only the card's, so a packet that goes out by a card names the
//! card's instead (docs/network-machine.md, "Reached from the network").

use std::net::Ipv4Addr;

/// One mDNS packet, and how far it has been read.
pub(super) struct Readdress<'packet> {
    packet: &'packet mut [u8],
    at: usize,
}

impl<'packet> Readdress<'packet> {
    /// Replaces `old` with `new` in every address record of `packet`. One that
    /// is malformed is left as it is from there on.
    pub(super) fn run(packet: &'packet mut [u8], old: Ipv4Addr, new: Ipv4Addr) {
        let _ = Self { packet, at: 12 }.records(old, new);
    }

    fn records(&mut self, old: Ipv4Addr, new: Ipv4Addr) -> Option<()> {
        let questions = self.number(4)?;
        let records = self.number(6)? + self.number(8)? + self.number(10)?;
        for _ in 0..questions {
            self.skip_name()?;
            self.at += 4;
        }
        for _ in 0..records {
            self.skip_name()?;
            let kind = self.number(self.at)?;
            let length = self.number(self.at + 8)?;
            let start = self.at + 10;
            self.at = start + length;
            let data = self.packet.get_mut(start..self.at)?;
            // 1 is an A record, which holds an IPv4 address.
            if kind == 1 && *data == old.octets() {
                data.copy_from_slice(&new.octets());
            }
        }
        Some(())
    }

    /// The two bytes at `at`, as a number.
    fn number(&self, at: usize) -> Option<usize> {
        let bytes = self.packet.get(at..at + 2)?;
        Some(usize::from(bytes[0]) << 8 | usize::from(bytes[1]))
    }

    /// Moves past a name: its labels, up to an empty one or to a pointer to
    /// the rest of it.
    fn skip_name(&mut self) -> Option<()> {
        loop {
            let length = *self.packet.get(self.at)?;
            self.at += match length {
                0 => 1,
                1..=63 => 1 + usize::from(length),
                192.. => 2,
                _ => return None,
            };
            if length == 0 || length >= 192 {
                return Some(());
            }
        }
    }
}

#[cfg(test)]
mod tests;
