//! The parts of a board.

use super::{Board, Firmware, Trait};

impl Board {
    /// QEMU's name for it, with the version its guest was installed on.
    #[must_use]
    pub fn machine(&self) -> &str {
        &self.machine
    }

    /// What it starts from.
    #[must_use]
    pub fn firmware(&self) -> &Firmware {
        &self.firmware
    }

    /// The Hyper-V interfaces it has, and values some of them take.
    #[must_use]
    pub fn hyperv(&self) -> &[(String, Option<String>)] {
        &self.hyperv
    }

    /// What else its definition asks for.
    #[must_use]
    pub fn traits(&self) -> &[Trait] {
        &self.traits
    }
}
