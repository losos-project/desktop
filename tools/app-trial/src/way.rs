//! The ways an app is opened.

use serde::{Deserialize, Serialize};

/// What LosOS puts around an app, in the parts that can be left out one at a
/// time. An app that opens without one of them has its problem there.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    /// The hardened allocator in the runtime.
    Allocator,
    /// Flatpak's patch: fewer system calls, and Landlock.
    SystemCalls,
    /// That it can't make machine code while it runs, unless it is a browser
    /// or has Java or Electron.
    Jit,
    /// The overrides for all apps: no files, and no unfiltered buses.
    Overrides,
    /// The network, X server, devices and names of `losos-app-machine`.
    Launcher,
    /// For Ubuntu's and Fedora's apps, all that LosOS has around them.
    Systems,
    /// For Windows' and macOS's apps, LosOS's server inside the system.
    Server,
}

impl Part {
    /// Those of a Flatpak.
    #[must_use]
    pub const fn all() -> [Self; 5] {
        [
            Self::Allocator,
            Self::SystemCalls,
            Self::Jit,
            Self::Overrides,
            Self::Launcher,
        ]
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Allocator => "allocator",
            Self::SystemCalls => "system calls",
            Self::Jit => "jit",
            Self::Overrides => "overrides",
            Self::Launcher => "launcher",
            Self::Systems => "linux systems",
            Self::Server => "app server",
        }
    }

    /// Its name for files and branches.
    #[must_use]
    pub fn slug(self) -> String {
        self.name().replace(' ', "-")
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    /// Flatpak as Flathub's apps are made for.
    Stock,
    /// As LosOS opens it.
    Ours,
    Without(Part),
}

impl Way {
    #[must_use]
    pub fn has(self, part: Part) -> bool {
        match self {
            Self::Stock => false,
            Self::Ours => true,
            Self::Without(left_out) => left_out != part,
        }
    }

    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Stock => "stock".to_owned(),
            Self::Ours => "ours".to_owned(),
            Self::Without(part) => format!("without-{}", part.slug()),
        }
    }

    /// What `flatpak run` is told. Without the launcher nothing knows which
    /// apps need machine code, so all may make it.
    #[must_use]
    pub fn options(self) -> Option<&'static str> {
        let refused = self.has(Part::Jit) && self.has(Part::Launcher);
        (self.has(Part::SystemCalls) && !refused).then_some("--allow=jit")
    }
}
