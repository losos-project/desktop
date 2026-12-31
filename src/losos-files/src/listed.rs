//! What the files machine says of the volumes it was given.

use losos_filesd::Lock;

use crate::Drive;

/// A line of the machine's list: a volume it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// What it is mounted as, or none if it is not.
    name: Option<String>,
    fstype: String,
    size: u64,
    device: String,
    serial: String,
}

impl Listed {
    /// Reads `losos-filesd list`, whose lines are name, filesystem, size,
    /// device and serial.
    #[must_use]
    pub fn read(list: &str) -> Vec<Self> {
        list.lines()
            .filter_map(|line| {
                let mut fields = line.split('\t').map(str::to_owned);
                Some(Self {
                    name: fields.next().filter(|name| !name.is_empty()),
                    fstype: fields.next()?,
                    size: fields.next()?.parse().ok()?,
                    device: fields.next()?,
                    serial: fields.next()?,
                })
            })
            .collect()
    }

    /// What it is mounted as, or none if it is not.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// What the machine calls its device.
    #[must_use]
    pub fn device(&self) -> &str {
        &self.device
    }

    /// The serial of the drive it is on.
    #[must_use]
    pub fn serial(&self) -> &str {
        &self.serial
    }

    /// Whether it is encrypted and nobody has unlocked it.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.name.is_none() && Lock::of(&self.fstype).is_some()
    }

    /// Whether it is what somebody unlocked a volume for.
    #[must_use]
    pub fn is_unlocked(&self) -> bool {
        self.name.is_some() && self.device.starts_with("dm-")
    }

    /// It as a drive that a person could open.
    #[must_use]
    pub fn drive(&self) -> Drive {
        let device = format!("stick-{}", self.device);
        Drive::new(&device, "", &self.fstype, self.size)
    }
}
