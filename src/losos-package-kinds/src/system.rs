//! The systems that open packages, and what the person is told about each.

/// A system whose apps this desktop opens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum System {
    Windows,
    Android,
    Ios,
    Ipados,
    Tvos,
    Macos,
    Ubuntu,
    Fedora,
    /// Not a machine: Flatpak's sandbox on this system.
    Flatpak,
}

impl System {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Android => "Android",
            Self::Ios => "iOS",
            Self::Ipados => "iPadOS",
            Self::Tvos => "tvOS",
            Self::Macos => "macOS",
            Self::Ubuntu => "Ubuntu",
            Self::Fedora => "Fedora",
            Self::Flatpak => "Flatpak",
        }
    }

    /// The program that runs it.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::Windows => "windows-app-support",
            Self::Android => "android-app-support",
            Self::Ios => "ios-app-support",
            Self::Ipados => "ipados-app-support",
            Self::Tvos => "tvos-app-support",
            Self::Macos => "macos-app-support",
            Self::Ubuntu => "ubuntu-app-support",
            Self::Fedora => "fedora-app-support",
            Self::Flatpak => "flatpak",
        }
    }

    /// Whether a package is installed there and not only opened, as a double
    /// click would.
    #[must_use]
    pub const fn installs(self) -> bool {
        !matches!(self, Self::Windows | Self::Macos)
    }

    /// Whether what is installed there stays closed: its apps are in the app
    /// grid, as this desktop's own are.
    #[must_use]
    pub const fn lists_apps(self) -> bool {
        matches!(self, Self::Ubuntu | Self::Fedora | Self::Flatpak)
    }

    /// The question about a package called `name`.
    #[must_use]
    pub fn question(self, name: &str) -> String {
        match self {
            Self::Flatpak => format!("Install “{name}”?"),
            _ if self.installs() => format!("Install “{name}” in {}?", self.name()),
            _ => format!("Open “{name}” in {}?", self.name()),
        }
    }

    /// What the package can do once it is open.
    #[must_use]
    pub const fn reach(self) -> &'static str {
        match self {
            // The person's home is a network drive there.
            Self::Windows => {
                "Programs in Windows can read and change the files in your home folder, \
                 so open it only if you trust where it comes from."
            }
            Self::Android => "It stays in Android, which can't see your files.",
            Self::Ios => "It stays in iOS, which can't see your files.",
            Self::Ipados => "It stays in iPadOS, which can't see your files.",
            Self::Tvos => "It stays in tvOS, which can't see your files.",
            Self::Macos => "It stays in macOS, which can't see your files.",
            Self::Ubuntu => "It stays in Ubuntu, which can't see your files.",
            Self::Fedora => "It stays in Fedora, which can't see your files.",
            Self::Flatpak => "It runs in a sandbox, which asks you before it opens your folders.",
        }
    }

    /// What it takes to have the system, for a person who does not.
    #[must_use]
    pub const fn setup(self) -> &'static str {
        match self {
            Self::Windows => {
                "Windows is not set up yet. That downloads about 9 GB and takes most of an \
                 hour, and then this opens."
            }
            Self::Android => {
                "Android is not set up yet. That downloads about 3 GB, and then this is \
                 installed."
            }
            Self::Ios | Self::Ipados => {
                "The system is not set up yet. That downloads about 11 GB, and then this is \
                 installed."
            }
            Self::Tvos => {
                "tvOS is not set up yet. That downloads about 5 GB, and then this is \
                 installed."
            }
            Self::Macos => {
                "macOS is not set up yet. That takes most of an hour and some steps of yours, \
                 and then this opens."
            }
            Self::Ubuntu | Self::Fedora => {
                "The system is not set up yet. That downloads about 1 GB, and then this is \
                 installed."
            }
            Self::Flatpak => "",
        }
    }
}
