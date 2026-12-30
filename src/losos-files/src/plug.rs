//! A drive as the files machine is given it.

use std::path::Path;

use miette::{IntoDiagnostic, Result, WrapErr};
use serde::{Deserialize, Serialize};

use crate::Drive;

/// A drive on the machine's USB controller, which the machine mounts as it
/// does a stick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plug {
    source: String,
    target: String,
    serial: String,
    read_only: bool,
    sectors: (u32, u32),
}

impl Plug {
    /// `drive`, whose device has the number `number`, under a serial that no
    /// stick can have: it is made up now.
    ///
    /// # Errors
    /// The kernel gives no random number.
    pub fn new(drive: &Drive, number: u64) -> Result<Self> {
        let uuid = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
            .into_diagnostic()
            .wrap_err("cannot make up a serial")?;
        // QEMU refuses a longer one than twenty characters.
        let serial: String = uuid
            .chars()
            .filter(char::is_ascii_hexdigit)
            .take(20)
            .collect();
        Ok(Self::with_serial(drive, number, &serial))
    }

    /// The same, under the serial `serial`.
    #[must_use]
    pub fn with_serial(drive: &Drive, number: u64, serial: &str) -> Self {
        Self {
            source: Path::new("/dev").join(drive.device()).display().to_string(),
            target: Self::target(number),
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

    /// libvirt's name for it, `sda` and on, which has to be the machine's
    /// only one: counted by the device's number, which is the PC's only one.
    fn target(number: u64) -> String {
        let mut letters = Vec::new();
        let mut left = number + 1;
        while left > 0 {
            left -= 1;
            letters.push(char::from(b'a' + u8::try_from(left % 26).unwrap_or(0)));
            left /= 26;
        }
        "sd".chars().chain(letters.into_iter().rev()).collect()
    }

    /// It as libvirt's XML has it.
    #[must_use]
    pub fn xml(&self) -> String {
        let Self {
            source,
            target,
            serial,
            ..
        } = self;
        let (logical, physical) = self.sectors;
        let read_only = if self.read_only { "<readonly/>" } else { "" };
        format!(
            "<disk type='block' device='disk'>\
             <driver name='qemu' type='raw' cache='none' discard='unmap'/>\
             <source dev='{source}'/>\
             <target dev='{target}' bus='usb'/>\
             <blockio logical_block_size='{logical}' physical_block_size='{physical}'/>\
             <serial>{serial}</serial>{read_only}\
             </disk>"
        )
    }
}
