//! The parts of a definition.

use super::{Board, Clock, Cpu, Cpus, Definition, Devices};

impl Definition {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its UUID, which `LosOS` gives one that has none.
    #[must_use]
    pub fn uuid(&self) -> Option<&str> {
        self.uuid.as_deref()
    }

    /// Its memory, in MiB.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.memory
    }

    /// Its processors.
    #[must_use]
    pub fn cpus(&self) -> Cpus {
        self.cpus
    }

    /// What it takes a processor for.
    #[must_use]
    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    /// Its board and firmware.
    #[must_use]
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Its clock.
    #[must_use]
    pub fn clock(&self) -> &Clock {
        &self.clock
    }

    /// Its devices.
    #[must_use]
    pub fn devices(&self) -> &Devices {
        &self.devices
    }

    /// The person it says that it is for.
    #[must_use]
    pub fn person(&self) -> Option<&str> {
        self.person.as_deref()
    }

    /// Whether it says that the OS runs a part of itself in it.
    #[must_use]
    pub fn service(&self) -> bool {
        self.service
    }
}
