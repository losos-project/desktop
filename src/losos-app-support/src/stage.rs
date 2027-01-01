//! The steps of a setup, in order.

use losos_words::t;

use crate::guest::Guest;

/// Where a setup is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    /// Podman pulls dockur's image.
    Machine,
    /// The container downloads the guest's installer from its maker.
    Download,
    /// The container unpacks and changes the installer.
    Prepare,
    /// The guest is up and installs itself.
    Install,
}

impl Stage {
    const ALL: [Self; 4] = [Self::Machine, Self::Download, Self::Prepare, Self::Install];

    /// Its place in [`Stage::labels`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|&stage| stage == self)
            .unwrap_or(0)
    }

    /// Every step in words.
    pub fn labels(guest: Guest) -> Vec<String> {
        let name = guest.name();
        Self::ALL
            .iter()
            .map(|stage| match stage {
                Self::Machine => t!("Get the virtual machine").to_owned(),
                Self::Download => t!("Download %{name}", name),
                Self::Prepare => t!("Prepare the installer").to_owned(),
                Self::Install => t!("Install %{name}", name),
            })
            .collect()
    }
}
