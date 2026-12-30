//! What an app asks.

use super::name::Name;
use super::record::Record;

/// What it may ask for, by the numbers DNS has for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Address = 1,
    Service = 12,
    Text = 16,
    LongAddress = 28,
    Place = 33,
}

impl Kind {
    const fn from(number: u16) -> Option<Self> {
        Some(match number {
            1 => Self::Address,
            12 => Self::Service,
            16 => Self::Text,
            28 => Self::LongAddress,
            33 => Self::Place,
            _ => return None,
        })
    }

    pub const fn number(self) -> u16 {
        self as u16
    }

    /// Whether `name` can have it, on the local network.
    fn fits(self, name: &Name) -> bool {
        match self {
            Self::Address | Self::LongAddress => name.is_near(),
            Self::Service => name.is_service(),
            Self::Text | Self::Place => name.is_instance(),
        }
    }
}

/// One question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    name: Name,
    kind: Kind,
    id: [u8; 2],
}

impl Asked {
    pub const fn name(&self) -> &Name {
        &self.name
    }

    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// The questions in `packet` that get an answer, of the first 16. Those
    /// after one that cannot be read are lost.
    pub fn read(packet: &[u8]) -> Vec<Self> {
        let number = |at: usize| Some(u16::from_be_bytes([*packet.get(at)?, *packet.get(at + 1)?]));
        // An answer, or another sort of question than for a name.
        if number(2).is_none_or(|flags| flags & 0xf800 != 0) {
            return Vec::new();
        }
        let mut at = 12;
        let mut next = || {
            let (name, end) = Name::read(packet, at)?;
            let (kind, class) = (number(end)?, number(end + 2)?);
            at = end + 4;
            // Its first bit asks for an answer to the asker alone.
            let internet = matches!(class & 0x7fff, 1 | 255);
            let kind = Kind::from(kind).filter(|kind| internet && kind.fits(&name));
            let id = [packet[0], packet[1]];
            Some(kind.map(|kind| Self { name, kind, id }))
        };
        let count = number(4).unwrap_or_default().min(16);
        (0..count).map_while(|_| next()).flatten().collect()
    }

    /// A packet with `found` for an answer, and `more` that the asker would
    /// ask for next. A `simple` asker gets its question back, and nothing to
    /// keep, for it does not hear when that changes.
    pub fn packet(&self, simple: bool, found: &[Record], more: &[Record]) -> Vec<u8> {
        let count = |records: &[Record]| u16::try_from(records.len()).unwrap_or(u16::MAX);
        let mut packet = Vec::new();
        packet.extend(if simple { self.id } else { [0; 2] });
        for number in [0x8400, u16::from(simple), count(found), 0, count(more)] {
            packet.extend(number.to_be_bytes());
        }
        if simple {
            self.name.write(&mut packet);
            packet.extend(self.kind.number().to_be_bytes());
            packet.extend(1_u16.to_be_bytes());
        }
        for record in found.iter().chain(more) {
            record.write(simple, &mut packet);
        }
        packet
    }
}
