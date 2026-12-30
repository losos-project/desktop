//! What there is to a name.

use super::name::Name;
use super::question::Kind;
use super::resolved::Lookup;

/// One record, as resolved has it from the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// All of it, with the names in it whole.
    bytes: Vec<u8>,
    /// Where its kind is, after its name.
    kind: usize,
}

impl Record {
    pub fn read(bytes: Vec<u8>) -> Option<Self> {
        let (_, kind) = Name::read(&bytes, 0)?;
        let size = bytes.get(kind + 8..kind + 10)?;
        let size = usize::from(u16::from_be_bytes([size[0], size[1]]));
        (bytes.len() == kind + 10 + size).then_some(Self { bytes, kind })
    }

    /// Into `packet`. A simple asker may keep it for ten seconds at most.
    pub fn write(&self, simple: bool, packet: &mut Vec<u8>) {
        let (before, rest) = self.bytes.split_at(self.kind + 4);
        let (kept, rest) = rest.split_at(4);
        let mut time = [0; 4];
        time.copy_from_slice(kept);
        let time = u32::from_be_bytes(time);
        let time = if simple { time.min(10) } else { time };
        packet.extend_from_slice(before);
        packet.extend(time.to_be_bytes());
        packet.extend_from_slice(rest);
    }

    /// For a service: which computer has it, at which port, what it says of
    /// itself, and that computer's addresses.
    pub fn place(&self, lookup: &impl Lookup) -> Vec<Self> {
        let Some(service) = self.name_at(0).filter(Name::is_instance) else {
            return Vec::new();
        };
        let mut place = lookup.records(&service, Kind::Place);
        // Behind its priority, its weight and its port.
        let computer = place.first().and_then(|place| place.name_at(6));
        place.extend(lookup.records(&service, Kind::Text));
        if let Some(computer) = computer.filter(Name::is_near) {
            for kind in [Kind::Address, Kind::LongAddress] {
                place.extend(lookup.records(&computer, kind));
            }
        }
        place
    }

    /// The name in what it says, at `at`.
    fn name_at(&self, at: usize) -> Option<Name> {
        Some(Name::read(&self.bytes, self.kind + 10 + at)?.0)
    }
}
