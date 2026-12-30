//! A drive as the files machine is given it.

use std::path::Path;

use losos_vm::Disk;
use miette::{IntoDiagnostic, Result, WrapErr};
use serde::{Deserialize, Serialize};

use crate::Drive;

/// A drive on the machine's USB controller, which the machine mounts as it
/// does a stick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plug {
    source: String,
    serial: String,
    read_only: bool,
    sectors: (u32, u32),
}

impl Plug {
    /// `drive`, under a serial that no stick can have: it is made up now.
    ///
    /// # Errors
    /// The kernel gives no random number.
    pub fn new(drive: &Drive) -> Result<Self> {
        let uuid = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
            .into_diagnostic()
            .wrap_err("cannot make up a serial")?;
        // QEMU refuses a longer one than twenty characters.
        let serial: String = uuid
            .chars()
            .filter(char::is_ascii_hexdigit)
            .take(20)
            .collect();
        Ok(Self::with_serial(drive, &serial))
    }

    /// The same, under the serial `serial`.
    #[must_use]
    pub fn with_serial(drive: &Drive, serial: &str) -> Self {
        Self {
            source: Path::new("/dev").join(drive.device()).display().to_string(),
            serial: serial.to_owned(),
            read_only: drive.is_read_only(),
            sectors: drive.sectors(),
        }
    }

    /// What the machine will know it by.
    #[must_use]
    pub fn serial(&self) -> &str {
        &self.serial
    }

    /// It as the machine's QEMU is handed it.
    #[must_use]
    pub fn disk(&self) -> Disk {
        Disk::new(Path::new(&self.source), &self.serial)
            .read_only(self.read_only)
            .sectors(self.sectors)
    }
}
