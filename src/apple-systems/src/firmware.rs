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

/// A system on Apple's servers: the files that are needed of its archive, or
/// an update, which is one file.
#[derive(Clone, Copy, Debug)]
pub struct Firmware {
    url: &'static str,
    members: &'static [Member],
    is_archive: bool,
}

impl Firmware {
    pub const fn of(system: System) -> Self {
        match system {
            System::Ios => Self::ios(),
            System::Ipados => Self::ipados(),
            System::Watchos => Self::watchos(),
            System::Tvos => Self::tvos(),
            System::Homeview => Self::homeview(),
            System::MacosArm64 => Self::macos_arm64(),
        }
    }

    pub const fn url(self) -> &'static str {
        self.url
    }

    /// Whether `url` is an archive with the members in it, and not the one
    /// member itself.
    pub const fn is_archive(self) -> bool {
        self.is_archive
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
            is_archive: true,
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
            is_archive: true,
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
            is_archive: true,
        }
    }

    /// 27.3 (24K312). Apple has only the update to it, which brings all of it.
    const fn tvos() -> Self {
        Self {
            url: "https://updates.cdn-apple.com/2026FallFCS/a93d10cd-4d00-446a-9de2-b795e2d4c68e/com_apple_MobileAsset_SoftwareUpdate/e5684ea174d0f327dbd3b8ecb297520eb0aa24f6d6d0a79facce1273800e80b3.aea",
            members: &[Member {
                name: "e5684ea174d0f327dbd3b8ecb297520eb0aa24f6d6d0a79facce1273800e80b3.aea",
                packed: 4_966_055_936,
            }],
            is_archive: false,
        }
    }

    /// 27.3 (24V669).
    const fn homeview() -> Self {
        Self {
            url: "https://updates.cdn-apple.com/2026FallFCS/3f1c29a3-3ef4-4b35-b4fd-c3db59a4fe11/HomeAccessory17,1,HomeAccessory17,2_27.3_24V669_Restore.ipsw",
            members: &[
                Member {
                    name: "Firmware/all_flash/DeviceTree.j490ap.im4p",
                    packed: 48_783,
                },
                Member {
                    name: "141-74088-081.dmg.aea",
                    packed: 7_449_083_904,
                },
            ],
            is_archive: true,
        }
    }

    /// 27.2.1 (26B131).
    const fn macos_arm64() -> Self {
        Self {
            url: "https://updates.cdn-apple.com/2026FallFCS/c202a724-db7e-4d56-917b-110aa0226507/UniversalMac_27.2.1_26B131_Restore.ipsw",
            members: &[
                Member {
                    name: "Firmware/all_flash/DeviceTree.j313ap.im4p",
                    packed: 43_125,
                },
                Member {
                    name: "141-12233-179.dmg",
                    packed: 32_865_328,
                },
                Member {
                    name: "141-12293-176.dmg.aea",
                    packed: 2_415_919_104,
                },
                Member {
                    name: "141-12228-174.dmg.aea",
                    packed: 11_274_289_152,
                },
            ],
            is_archive: true,
        }
    }
}

#[cfg(test)]
mod tests;
