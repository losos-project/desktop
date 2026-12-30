//! A machine's name, and what its unit and folders are called by it.

use std::fmt::Write;

use crate::{Error, Result};

/// A machine's name that can be a folder's.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Name(String);

impl Name {
    /// Takes `name` if it can be a machine's. More can than `losos-machine`
    /// gives one: people named theirs in other programs before.
    ///
    /// # Errors
    /// It cannot.
    pub fn new(name: &str) -> Result<Name> {
        let usable = (1..=100).contains(&name.len())
            && !name.starts_with('.')
            && !name.chars().any(|c| c == '/' || c.is_control());
        if usable {
            Ok(Name(name.to_owned()))
        } else {
            Err(Error::Name(name.to_owned()))
        }
    }

    /// The name of the machine whose unit's instance is `instance`.
    ///
    /// # Errors
    /// It is no machine's.
    pub fn of_instance(instance: &str) -> Result<Name> {
        let mut bytes = Vec::with_capacity(instance.len());
        let mut rest = instance;
        while let Some(first) = rest.chars().next() {
            let escaped = rest
                .strip_prefix("\\x")
                .and_then(|rest| rest.get(..2))
                .and_then(|digits| u8::from_str_radix(digits, 16).ok());
            if let Some(byte) = escaped {
                bytes.push(byte);
                rest = &rest[4..];
            } else {
                let length = first.len_utf8();
                bytes.extend_from_slice(&rest.as_bytes()[..length]);
                rest = &rest[length..];
            }
        }
        let name = String::from_utf8(bytes).map_err(|_| Error::Name(instance.to_owned()))?;
        Name::new(&name)
    }

    /// The name itself.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }

    /// The instance of its unit: the name as `systemd-escape` writes it, with
    /// `\x20` and the like. A `-` left as it is would be read as a `/`.
    #[must_use]
    pub fn instance(&self) -> String {
        self.written(b":_.", "\\x")
    }

    /// The folder its screen is in: the name, with `~20` and the like for
    /// what an address that a viewer opens has no room for.
    #[must_use]
    pub fn screen(&self) -> String {
        self.written(b"_.-", "~")
    }

    /// The name, with `mark` and its number for each byte that is neither a
    /// letter, a digit nor `plain`.
    fn written(&self, plain: &[u8], mark: &str) -> String {
        let mut written = String::with_capacity(self.0.len());
        for byte in self.0.bytes() {
            if byte.is_ascii_alphanumeric() || plain.contains(&byte) {
                written.push(char::from(byte));
            } else {
                // Writing to a String does not fail.
                let _ = write!(written, "{mark}{byte:02x}");
            }
        }
        written
    }

    /// The unit that runs it.
    #[must_use]
    pub fn unit(&self) -> String {
        format!("losos-machine@{}.service", self.instance())
    }

    /// The unit of its TPM.
    #[must_use]
    pub fn tpm_unit(&self) -> String {
        format!("losos-machine-tpm@{}.service", self.instance())
    }
}
