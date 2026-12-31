//! The ways an app is opened.

use std::{ffi::OsString, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::kit::Kit;

/// What LosOS puts around an app, in the parts that can be left out one at a
/// time. An app that opens without one of them has its problem there.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    /// The hardened allocator in the runtime.
    Allocator,
    /// Flatpak's patch: fewer system calls, and Landlock.
    SystemCalls,
    /// The overrides for all apps: no files, and no unfiltered buses.
    Overrides,
    /// The network, X server, devices and names of `losos-app-machine`.
    Launcher,
    /// For Ubuntu's and Fedora's apps, all that LosOS has around them.
    Systems,
}

impl Part {
    /// Those of a Flatpak.
    pub const fn all() -> [Self; 4] {
        [
            Self::Allocator,
            Self::SystemCalls,
            Self::Overrides,
            Self::Launcher,
        ]
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Allocator => "allocator",
            Self::SystemCalls => "system calls",
            Self::Overrides => "overrides",
            Self::Launcher => "launcher",
            Self::Systems => "linux systems",
        }
    }

    /// Its name for files and branches.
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
    pub fn has(self, part: Part) -> bool {
        match self {
            Self::Stock => false,
            Self::Ours => true,
            Self::Without(left_out) => left_out != part,
        }
    }

    pub fn name(self) -> String {
        match self {
            Self::Stock => "stock".to_owned(),
            Self::Ours => "ours".to_owned(),
            Self::Without(part) => format!("without-{}", part.slug()),
        }
    }

    /// The `flatpak` that opens the app.
    fn flatpak(self, kit: &Kit) -> PathBuf {
        kit.path(
            match (self.has(Part::Launcher), self.has(Part::SystemCalls)) {
                (true, true) => "launcher",
                (true, false) => "launcher-stock",
                (false, true) => "patched",
                (false, false) => "stock",
            },
        )
    }

    /// What a session has set for this way.
    pub fn environment(self, kit: &Kit) -> Vec<(&'static str, OsString)> {
        let flatpak = self.flatpak(kit);
        // The one without the launcher's, which has the portal.
        let base = kit.path(if self.has(Part::SystemCalls) {
            "patched"
        } else {
            "stock"
        });
        // Stock Flatpak doesn't know the file, so the account has it then.
        let config = if self.has(Part::Overrides) && self.has(Part::SystemCalls) {
            "config"
        } else {
            "no-config"
        };
        let mut path = flatpak.join("bin").into_os_string();
        path.push(":");
        path.push(kit.path("bin"));
        path.push(":/usr/bin:/bin");
        let mut data = kit.path("share").into_os_string();
        data.push(":");
        data.push(base.join("share"));
        let mut all = vec![
            ("PATH", path),
            ("XDG_DATA_DIRS", data),
            ("FLATPAK_CONFIG_DIR", kit.path(config).into()),
        ];
        if self.has(Part::Launcher) {
            let portal = flatpak.join("libexec/flatpak-for-portal");
            all.push(("FLATPAK", portal.into()));
        }
        all
    }
}
