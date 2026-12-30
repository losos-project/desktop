//! Where Apple keeps each system, and which files of it are needed: the
//! ones `fwprep install` reads.

use crate::system::System;

/// A file in Apple's archive, and how many bytes it takes up there.
#[derive(Clone, Copy, Debug)]
pub struct Member {
    name: &'static str,
    packed: u64,
}

impl Member {
    /// Its name, with the archive's folders.
    pub const fn name(self) -> &'static str {
        self.name
    }

    pub const fn packed(self) -> u64 {
        self.packed
    }

    /// Its name without the archive's folders.
    pub fn file_name(self) -> &'static str {
        self.name
            .rsplit_once('/')
            .map_or(self.name, |(_, name)| name)
    }
}

/// A system's archive on Apple's servers.
#[derive(Clone, Copy, Debug)]
pub struct Firmware {
    url: &'static str,
    members: &'static [Member],
}

impl Firmware {
    pub const fn of(system: System) -> Self {
        match system {
            System::Ios => Self::ios(),
            System::Ipados => Self::ipados(),
            System::Watchos => Self::watchos(),
        }
    }

    pub const fn url(self) -> &'static str {
        self.url
    }

    pub const fn members(self) -> &'static [Member] {
        self.members
    }

    /// What is downloaded of it.
    pub fn bytes(self) -> u64 {
        self.members.iter().map(|member| member.packed).sum()
    }

    /// 27.2.1 (24B156).
    const fn ios() -> Self {
        Self {
            url: "https://updates.cdn-apple.com/2026FallFCS/c88fcdd7-5c0b-4f57-81f3-42fc081327fc/iPhone14,7_27.2.1_24B156_Restore.ipsw",
            members: &[
                Member {
                    name: "Firmware/all_flash/DeviceTree.d27ap.im4p",
                    packed: 51_588,
                },
                Member {
                    name: "141-08824-252.dmg",
                    packed: 8_965_061,
                },
                Member {
                    name: "141-09773-235.dmg.aea",
                    packed: 2_415_919_104,
                },
                Member {
                    name: "141-10327-223.dmg.aea",
                    packed: 8_388_608_000,
                },
            ],
        }
    }

    /// 27.2.1 (24B156).
    const fn ipados() -> Self {
        Self {
            url: "https://updates.cdn-apple.com/2026FallFCS/3817acb0-03ca-45b0-9e74-e37622c5d7a6/iPad_Fall_2021_27.2.1_24B156_Restore.ipsw",
            members: &[
                Member {
                    name: "Firmware/all_flash/DeviceTree.j310ap.im4p",
                    packed: 40_094,
                },
                Member {
                    name: "141-08824-252.dmg",
                    packed: 8_965_061,
                },
                Member {
                    name: "141-09336-234.dmg.aea",
                    packed: 2_415_919_104,
                },
                Member {
                    name: "141-10472-224.dmg.aea",
                    packed: 8_053_063_680,
                },
            ],
        }
    }

    /// 27.2 (24S118).
    const fn watchos() -> Self {
        Self {
            url: "https://updates.cdn-apple.com/2026FallFCS/fullrestores/142-48899/8300757E-0764-4393-ACB8-F3B486BF7D19/Watch7,1_27.2_24S118_Restore.ipsw",
            members: &[
                Member {
                    name: "Firmware/all_flash/DeviceTree.n207sap.im4p",
                    packed: 39_628,
                },
                Member {
                    name: "141-08453-168.dmg.aea",
                    packed: 5_033_164_800,
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests;
