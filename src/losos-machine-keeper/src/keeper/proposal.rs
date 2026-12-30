//! What a definition that someone asks to be kept says.

use super::Proposal;
use crate::{Name, Wants};

impl Proposal {
    /// Whose it is.
    #[must_use]
    pub fn name(&self) -> &Name {
        &self.name
    }

    /// What it wants of the computer.
    #[must_use]
    pub fn wants(&self) -> &Wants {
        &self.wants
    }

    /// What the one before it had.
    #[must_use]
    pub fn before(&self) -> &Wants {
        &self.before
    }

    /// Whom it says that it is for.
    #[must_use]
    pub fn person(&self) -> Option<&str> {
        self.person.as_deref()
    }
}
