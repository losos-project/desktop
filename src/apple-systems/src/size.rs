//! Sizes in words.

use std::fmt;

/// A number of bytes, shown in GB or MB as disks and downloads are sold.
#[derive(Clone, Copy, Debug)]
pub struct Size(pub u64);

impl Size {
    /// How much of `whole` this is, in percent to a tenth, as dockur gives
    /// its own.
    pub fn percent_of(self, whole: Self) -> f64 {
        let tenths = self.0.min(whole.0) * 1000 / whole.0.max(1);
        f64::from(u32::try_from(tenths).unwrap_or(1000)) / 10.0
    }
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tenths = self.0 / 100_000_000;
        if tenths >= 10 {
            write!(f, "{}.{} GB", tenths / 10, tenths % 10)
        } else {
            write!(f, "{} MB", self.0 / 1_000_000)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Size;

    #[test]
    fn reads_in_megabytes_then_gigabytes() {
        assert_eq!(Size(198_970_145).to_string(), "198 MB");
        assert_eq!(Size(8_471_603_200).to_string(), "8.4 GB");
    }
}
