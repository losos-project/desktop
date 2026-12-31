//! Encrypted volumes: how each kind is told and opened.

use std::io::{self, Read};

/// How a volume is encrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    Luks,
    BitLocker,
}

impl Lock {
    /// The one of a type that `lsblk` or `blkid` names, or none if that is
    /// not encrypted.
    #[must_use]
    pub fn of(fstype: &str) -> Option<Self> {
        [Self::Luks, Self::BitLocker]
            .into_iter()
            .find(|lock| lock.fstype() == fstype)
    }

    /// What `lsblk` calls it.
    #[must_use]
    pub const fn fstype(self) -> &'static str {
        match self {
            Self::Luks => "crypto_LUKS",
            Self::BitLocker => "BitLocker",
        }
    }

    /// What `cryptsetup` calls it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Luks => "luks",
            Self::BitLocker => "bitlk",
        }
    }

    /// Whether `volume` is one of `BitLocker`'s, which `BusyBox` does not know.
    /// A stick's starts as FAT and says so only further on.
    ///
    /// # Errors
    /// It cannot be read.
    pub fn is_bitlocker(volume: &mut impl Read) -> io::Result<bool> {
        let stick = b"\x3b\xd6\x67\x49\x29\x2e\xd8\x4a\x83\x99\xf6\xa3\x39\xe3\xd0\x01";
        let mut start = [0; 512];
        volume.read_exact(&mut start)?;
        Ok(start[3..11] == *b"-FVE-FS-"
            || (start[3..11] == *b"MSWIN4.1" && start[424..440] == *stick))
    }
}
