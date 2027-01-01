//! One record as DNS writes it: whose it is, its kind, its class, how long it
//! holds, and what it says.

/// What resolved has of a name on one network card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    card: i32,
    said: Vec<u8>,
}

impl Record {
    /// Resolved writes the names in it whole, so none points elsewhere.
    pub fn read(card: i32, bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes;
        while let Some((_, after)) = Self::label(rest) {
            rest = after;
        }
        // The name's end, two bytes each for kind and class, four for the
        // time, and two for the size of the rest.
        let size = rest.get(9..11)?;
        let said = rest.get(11..)?;
        let size = usize::from(u16::from_be_bytes([size[0], size[1]]));
        (rest[0] == 0 && said.len() == size).then(|| Self {
            card,
            said: said.to_vec(),
        })
    }

    pub const fn card(&self) -> i32 {
        self.card
    }

    pub fn said(&self) -> &[u8] {
        &self.said
    }

    /// The service it points to, without its kind: `Office` for
    /// `Office._ipp._tcp.local`.
    pub fn service(&self) -> Option<String> {
        let (label, _) = Self::label(&self.said)?;
        Some(String::from_utf8_lossy(label).into_owned())
    }

    /// The first part of a name, and what is behind it.
    fn label(name: &[u8]) -> Option<(&[u8], &[u8])> {
        let (size, rest) = name.split_first()?;
        let size = usize::from(*size);
        (1..64)
            .contains(&size)
            .then(|| rest.split_at_checked(size))?
    }
}
