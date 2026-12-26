//! The regions the Digital Markets Act tells apart.

/// The EU's member states, by ISO 3166-1 alpha-2 code. The DMA counts users
/// "established or located in the Union".
const EU: [&str; 27] = [
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

/// The rest of the EEA, which the DMA applies to as well: the choice
/// screens show here too, though the count is the EU's.
const EEA_ONLY: [&str; 3] = ["IS", "LI", "NO"];

/// Where a request comes from, as far as the DMA is concerned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Region {
    /// An EU member state: counted, and shown the screens.
    Eu,
    /// Iceland, Liechtenstein or Norway: shown the screens, not counted.
    Eea,
    /// Anywhere else, or unknown.
    Other,
}

impl Region {
    /// The region of a country code, as the edge network reports it from
    /// the request's address. Only the code is used; the address is not.
    #[must_use]
    pub fn of(country: &str) -> Self {
        let country = country.trim();
        if EU.contains(&country) {
            Self::Eu
        } else if EEA_ONLY.contains(&country) {
            Self::Eea
        } else {
            Self::Other
        }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Eu => "eu",
            Self::Eea => "eea",
            Self::Other => "other",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_come_from_the_country_code() {
        assert_eq!(Region::of("SK"), Region::Eu);
        assert_eq!(Region::of("LI"), Region::Eea);
        assert_eq!(Region::of("CH"), Region::Other);
        assert_eq!(Region::of("GB"), Region::Other);
        assert_eq!(Region::of(""), Region::Other);
        assert_eq!(Region::of("sk"), Region::Other);
    }
}
