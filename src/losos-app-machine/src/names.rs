//! Names checked before they become part of a path or an argument.

use std::fmt;

use miette::{Result, bail};

/// An app's ID, such as `org.gnome.Calculator`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppId(String);

impl AppId {
    /// D-Bus's rule for a name, which Flatpak's IDs follow: two or more
    /// parts of letters, digits, `_` and `-`, none starting with a digit.
    pub fn parse(id: &str) -> Result<Self> {
        let part = |part: &str| {
            part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        };
        if id.len() > 255 || !id.contains('.') || !id.split('.').all(part) {
            bail!("{id:?} is not an app's ID");
        }
        Ok(Self(id.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_id_is_an_id() {
        assert!(AppId::parse("org.gnome.Calculator").is_ok());
        assert!(AppId::parse("io.github._0x.app-1").is_ok());
        for bad in [
            "",
            "calculator",
            "../../etc",
            "a..b",
            "-a.b",
            "a.b/c",
            "a.1b",
        ] {
            assert!(AppId::parse(bad).is_err(), "{bad}");
        }
    }
}
