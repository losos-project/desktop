//! What a machine is given to run on, beside its definition.

use std::path::Path;

use super::Given;

/// What a file is handed over for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    /// To be read.
    Read,
    /// To be read and written.
    Write,
    /// The same, around the computer's page cache.
    Direct,
    /// A key, copied to a file that is only in memory.
    Secret,
    /// A socket something listens at, already connected.
    Socket,
    /// A folder, and what is in it.
    Folder,
}

impl Given {
    /// What every machine has: whether the computer can run it on its own
    /// processor, and the folders for its sockets and for its screen.
    #[must_use]
    pub fn new(kvm: bool, folder: &Path, screen: &Path) -> Given {
        Given {
            kvm,
            folder: folder.display().to_string(),
            screen: screen.display().to_string(),
            ..Given::default()
        }
    }

    /// The firmware's code and this machine's variables, with UEFI.
    #[must_use]
    pub fn firmware(self, firmware: Option<(String, String)>) -> Given {
        Given { firmware, ..self }
    }

    /// Its vsock address, when it has one.
    #[must_use]
    pub fn cid(self, cid: Option<u32>) -> Given {
        Given { cid, ..self }
    }

    /// The computer's ends of its network cards, in their order.
    #[must_use]
    pub fn ports(self, ports: Vec<String>) -> Given {
        Given { ports, ..self }
    }

    /// The nodes of the USB devices it gets that are plugged in.
    #[must_use]
    pub fn usb(self, usb: Vec<String>) -> Given {
        Given { usb, ..self }
    }

    /// Its TPM's socket, when it has one.
    #[must_use]
    pub fn tpm(self, tpm: Option<String>) -> Given {
        Given { tpm, ..self }
    }

    /// The key of its encrypted disks.
    #[must_use]
    pub fn key(self, key: Option<String>) -> Given {
        Given { key, ..self }
    }

    /// What the computer's own firmware says of it, as QEMU takes it.
    #[must_use]
    pub fn identity(self, identity: Vec<String>) -> Given {
        Given { identity, ..self }
    }
}
