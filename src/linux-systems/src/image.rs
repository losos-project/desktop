//! What is downloaded: each system's own image for virtual machines.
//! `tools/refresh-linux-image` writes newer ones in here.

use crate::system::System;

/// An image on its makers' server.
#[derive(Clone, Copy, Debug)]
pub struct Image {
    url: &'static str,
    bytes: u64,
    sha256: &'static str,
}

impl Image {
    pub const fn of(system: System) -> Self {
        match system {
            System::Ubuntu => Self {
                url: "https://cloud-images.ubuntu.com/minimal/releases/resolute/release-20261215/ubuntu-26.04-minimal-cloudimg-amd64.img",
                bytes: 403_728_896,
                sha256: "6276f470cea9c21de7398fddc0bc4fece670cded8b054792a797e5f80586fd2b",
            },
            System::Fedora => Self {
                url: "https://download.fedoraproject.org/pub/fedora/linux/releases/45/Cloud/x86_64/images/Fedora-Cloud-Base-Generic-45-1.4.x86_64.qcow2",
                bytes: 606_732_288,
                sha256: "50bdc5e70f6a24f540932d15411c1c6ae9fcfa40fb990d876d83c5cc823b2ad0",
            },
        }
    }

    pub const fn url(self) -> &'static str {
        self.url
    }

    pub const fn bytes(self) -> u64 {
        self.bytes
    }

    pub const fn sha256(self) -> &'static str {
        self.sha256
    }
}
