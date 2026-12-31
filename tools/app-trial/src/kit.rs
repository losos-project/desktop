//! What is built with Nix: both Flatpaks, and a desktop to open windows on.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::way::{Part, Way};

/// The folder kit.nix makes.
#[derive(Clone, Debug)]
pub struct Kit(PathBuf);

impl Kit {
    pub fn at(folder: &Path) -> std::io::Result<Self> {
        folder.canonicalize().map(Self)
    }

    pub fn path(&self, part: &str) -> PathBuf {
        self.0.join(part)
    }

    pub fn program(&self, name: &str) -> PathBuf {
        self.0.join("bin").join(name)
    }

    /// The `flatpak` that opens an app this way.
    fn flatpak(&self, way: Way) -> PathBuf {
        self.path(
            match (way.has(Part::Launcher), way.has(Part::SystemCalls)) {
                (true, true) => "launcher",
                (true, false) => "launcher-stock",
                (false, true) => "patched",
                (false, false) => "stock",
            },
        )
    }

    /// What a session has set for this way.
    pub fn environment(&self, way: Way) -> Vec<(&'static str, OsString)> {
        let flatpak = self.flatpak(way);
        // The one without the launcher's, which has the portal.
        let base = self.path(if way.has(Part::SystemCalls) {
            "patched"
        } else {
            "stock"
        });
        // Stock Flatpak doesn't know the file, so the account has it then.
        let config = if way.has(Part::Overrides) && way.has(Part::SystemCalls) {
            "config"
        } else {
            "no-config"
        };
        let mut path = flatpak.join("bin").into_os_string();
        path.push(":");
        path.push(self.path("bin"));
        path.push(":/usr/bin:/bin");
        let mut data = self.path("share").into_os_string();
        data.push(":");
        data.push(base.join("share"));
        let mut all = vec![
            ("PATH", path),
            ("XDG_DATA_DIRS", data),
            ("FLATPAK_CONFIG_DIR", self.path(config).into()),
        ];
        if way.has(Part::Launcher) {
            let portal = flatpak.join("libexec/flatpak-for-portal");
            all.push(("FLATPAK", portal.into()));
        }
        all
    }
}
