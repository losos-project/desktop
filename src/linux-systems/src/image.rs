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
                url: "https://cloud-images.ubuntu.com/releases/26.04/release-20261212/ubuntu-26.04-server-cloudimg-amd64.img",
                bytes: 846_237_696,
                sha256: "3deac6366b7ab3a2f0c60e96292362ec707ea245c8a5d3cbdff02f5afaa6f1c0",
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
