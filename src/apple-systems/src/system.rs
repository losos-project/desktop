//! The systems, and what each is called.

use app_support_common::sleep::Sleep;

/// One of Apple's systems that app support runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Ios,
    Ipados,
    Watchos,
    Tvos,
    Homeview,
    /// macOS for Macs with Apple's own chips.
    MacosArm64,
}

impl System {
    pub const fn all() -> [Self; 6] {
        [
            Self::Ios,
            Self::Ipados,
            Self::Watchos,
            Self::Tvos,
            Self::Homeview,
            Self::MacosArm64,
        ]
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::all().into_iter().find(|system| system.key() == name)
    }

    /// Its name to people.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ios => "iOS",
            Self::Ipados => "iPadOS",
            Self::Watchos => "watchOS",
            Self::Tvos => "tvOS",
            Self::Homeview => "HomeView",
            Self::MacosArm64 => "macOS 27",
        }
    }

    /// Its name to programs, and its units' instance.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ios => "ios",
            Self::Ipados => "ipados",
            Self::Watchos => "watchos",
            Self::Tvos => "tvos",
            Self::Homeview => "homeview",
            Self::MacosArm64 => "macos-arm64",
        }
    }

    /// The program that runs it, and its folders' name.
    pub const fn command(self) -> &'static str {
        match self {
            Self::Ios => "ios-app-support",
            Self::Ipados => "ipados-app-support",
            Self::Watchos => "watchos-app-support",
            Self::Tvos => "tvos-app-support",
            Self::Homeview => "homeview-app-support",
            Self::MacosArm64 => "macos-arm64-app-support",
        }
    }

    pub fn sleep(self) -> Sleep {
        Sleep::of(self.key())
    }

    /// The desktop's app for it (derisk's core-app-support).
    pub fn app(self) -> String {
        format!("org.derisk.{}", self.key())
    }

    /// The device whose firmware it is, which it takes this computer for.
    pub const fn device(self) -> &'static str {
        match self {
            Self::Ios => "iPhone14,7",
            Self::Ipados => "iPad14,1",
            Self::Watchos => "Watch7,1",
            Self::Tvos => "AppleTV14,1",
            Self::Homeview => "HomeAccessory17,1",
            Self::MacosArm64 => "MacBookAir10,1",
        }
    }

    /// Whether it is an iPhone's or an iPad's.
    pub const fn is_ios(self) -> bool {
        matches!(self, Self::Ios | Self::Ipados)
    }

    pub const fn is_mac(self) -> bool {
        matches!(self, Self::MacosArm64)
    }

    /// Whether iDroid's installer is built for it.
    pub const fn has_installer(self) -> bool {
        self.is_ios() || matches!(self, Self::Tvos)
    }

    /// Its display, when its programs draw it with Metal alone, which the
    /// graphics host then carries out.
    pub const fn metal_display(self) -> Option<(u32, u32)> {
        match self {
            Self::Ios | Self::Ipados | Self::Watchos => None,
            Self::Tvos => Some((3840, 2160)),
            Self::Homeview => Some((1088, 1088)),
            Self::MacosArm64 => Some((1920, 1080)),
        }
    }

    /// The free space a setup needs from its start to its end: the download,
    /// which goes once it is unpacked, and the system.
    pub const fn gigabytes(self) -> u64 {
        match self {
            Self::Ios | Self::Ipados => 40,
            Self::Watchos => 24,
            Self::Tvos => 26,
            Self::Homeview => 29,
            Self::MacosArm64 => 65,
        }
    }
}

#[cfg(test)]
mod tests;
