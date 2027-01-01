//! The C library's version.

/// The numbers of a version such as `2.42-51`, in order.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Version(Vec<u32>);

impl Version {
    /// Only the numbers in front of the packager's own, after the dash: a
    /// program built with 2.42-51 runs with 2.42-50 too.
    pub fn parse(text: &str) -> Self {
        let upstream = text.trim().split('-').next().unwrap_or_default();
        Self(upstream.split('.').map_while(|n| n.parse().ok()).collect())
    }

    /// Whether programs built with `self` have all that those built with
    /// `other` need.
    pub fn covers(&self, other: &Self) -> bool {
        !other.0.is_empty() && self >= other
    }
}

#[cfg(test)]
mod tests;
