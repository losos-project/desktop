//! The systems, and what each runs as.

use app_support_common::sleep::Sleep;

/// A system that app support runs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum System {
    Windows,
    Macos,
    PureDarwin,
    Android,
    Ubuntu,
    Fedora,
    Ios,
    Ipados,
    Watchos,
    Tvos,
    Homeview,
    MacosArm64,
}

/// What a system's processes are in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Place {
    /// The person's container of this name.
    Container(&'static str),
    /// The person's unit.
    Unit(String),
}

/// How a system gives its memory back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Way {
    /// It is frozen and its memory goes to swap, so it goes on in a moment.
    Freeze,
    /// It is stopped, and the next app starts it.
    Stop,
}

impl System {
    pub const fn all() -> [Self; 12] {
        [
            Self::Windows,
            Self::Macos,
            Self::PureDarwin,
            Self::Android,
            Self::Ubuntu,
            Self::Fedora,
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

    /// Its name to programs, as its own app support has it.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Macos => "macos",
            Self::PureDarwin => "puredarwin",
            Self::Android => "android",
            Self::Ubuntu => "ubuntu",
            Self::Fedora => "fedora",
            Self::Ios => "ios",
            Self::Ipados => "ipados",
            Self::Watchos => "watchos",
            Self::Tvos => "tvos",
            Self::Homeview => "homeview",
            Self::MacosArm64 => "macos-arm64",
        }
    }

    pub fn sleep(self) -> Sleep {
        Sleep::of(self.key())
    }

    pub fn place(self) -> Place {
        let key = self.key();
        match self {
            Self::Windows => Place::Container("Windows"),
            Self::Macos => Place::Container("macOS"),
            Self::PureDarwin => Place::Unit("puredarwin.service".to_owned()),
            Self::Android => Place::Unit("android-app-support.service".to_owned()),
            Self::Ubuntu | Self::Fedora => Place::Unit(format!("linux-system@{key}.service")),
            _ => Place::Unit(format!("apple-system@{key}.service")),
        }
    }

    /// The unit that sets it up, which it is in use by. `PureDarwin` sets
    /// itself up.
    pub fn setup(self) -> Option<String> {
        let key = self.key();
        match self {
            Self::Windows | Self::Macos | Self::Android => {
                Some(format!("{key}-app-support-setup.service"))
            }
            Self::PureDarwin => None,
            Self::Ubuntu | Self::Fedora => Some(format!("linux-system-setup@{key}.service")),
            _ => Some(format!("apple-system-setup@{key}.service")),
        }
    }

    /// Android saves itself as it stops, and is back in seconds. For macOS
    /// a sleep would be hours that pass at once, with no word from any of its
    /// programs, for which its watchdog may restart it.
    pub const fn way(self) -> Way {
        match self {
            Self::Macos | Self::Android => Way::Stop,
            _ => Way::Freeze,
        }
    }

    /// The command that stops it.
    pub fn command(self) -> String {
        match self {
            Self::PureDarwin => "puredarwin".to_owned(),
            _ => format!("{}-app-support", self.key()),
        }
    }
}

#[cfg(test)]
mod tests;
