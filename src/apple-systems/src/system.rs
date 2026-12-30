//! The systems, and what each is called.

/// One of Apple's systems that can draw without a graphics card.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Ios,
    Ipados,
    Watchos,
}

impl System {
    #[cfg(test)]
    pub const ALL: [Self; 3] = [Self::Ios, Self::Ipados, Self::Watchos];

    pub fn named(name: &str) -> Option<Self> {
        match name {
            "ios" => Some(Self::Ios),
            "ipados" => Some(Self::Ipados),
            "watchos" => Some(Self::Watchos),
            _ => None,
        }
    }

    /// Its name to people.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ios => "iOS",
            Self::Ipados => "iPadOS",
            Self::Watchos => "watchOS",
        }
    }

    /// Its name to programs, and its units' instance.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ios => "ios",
            Self::Ipados => "ipados",
            Self::Watchos => "watchos",
        }
    }

    /// The program that runs it, and its folders' name.
    pub const fn command(self) -> &'static str {
        match self {
            Self::Ios => "ios-app-support",
            Self::Ipados => "ipados-app-support",
            Self::Watchos => "watchos-app-support",
        }
    }

    /// The device whose firmware it is, which it takes this computer for.
    pub const fn device(self) -> &'static str {
        match self {
            Self::Ios => "iPhone14,7",
            Self::Ipados => "iPad14,1",
            Self::Watchos => "Watch7,1",
        }
    }

    /// Whether iDroid's own helpers, its installer among them, are built
    /// for it.
    pub const fn has_helpers(self) -> bool {
        !matches!(self, Self::Watchos)
    }

    /// The free space a setup needs from its start to its end: the download,
    /// which goes once it is unpacked, and the system.
    pub const fn gigabytes(self) -> u64 {
        match self {
            Self::Ios | Self::Ipados => 40,
            Self::Watchos => 24,
        }
    }
}
