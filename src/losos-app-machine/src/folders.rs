//! What of the host's a machine sees, and where.

use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

use crate::instance::Instance;
use crate::machine::Machine;
use crate::port::Port;

/// Where the machine has what is not at the host's path.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// The app's folder of the document portal, until the guest mounts it.
    Documents,
    Sockets,
    Sound,
}

impl Place {
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Documents => "/losos/documents",
            Self::Sockets => "/losos/sockets",
            Self::Sound => "/losos/sound",
        }
    }
}

impl Machine<'_> {
    /// `krun.vsock_ports`: each port and its socket as the container sees it.
    pub(crate) fn sockets(ports: &[Port]) -> String {
        let socket = |port: &Port| match port {
            Port::Sound => format!("{}:{}", port.number(), Place::Sound.path()),
            _ => format!(
                "{}:{}/{}",
                port.number(),
                Place::Sockets.path(),
                port.socket()
            ),
        };
        ports.iter().map(socket).collect::<Vec<_>>().join(",")
    }

    /// Every folder of the host's the machine sees: the programs and the
    /// installed apps to read, and the app's own data and files.
    pub(crate) fn folders(
        &self,
        instance: &Instance,
        sound: &Path,
        ports: &[Port],
    ) -> Result<Vec<(PathBuf, PathBuf, &'static str)>> {
        let person = self.person();
        let data = person.data(self.app());
        let home = person.home_for(self.app());
        for folder in [&data, &home] {
            std::fs::create_dir_all(folder)
                .into_diagnostic()
                .wrap_err_with(|| format!("making {}", folder.display()))?;
        }
        let same = |path: PathBuf, mode| (path.clone(), path, mode);
        let mut folders = vec![
            same("/nix/store".into(), "ro"),
            (home, person.home.clone(), "rw"),
            same(data, "rw"),
            (instance.sockets(), Place::Sockets.path().into(), "ro"),
        ];
        for installation in ["/var/lib/flatpak".into(), person.installation()] {
            if installation.exists() {
                folders.push(same(installation, "ro"));
            }
        }
        let documents = person.runtime.join("doc/by-app").join(self.app().as_str());
        if documents.exists() {
            folders.push((documents, Place::Documents.path().into(), "rw"));
        }
        if ports.contains(&Port::Sound) {
            folders.push((sound.into(), Place::Sound.path().into(), "ro"));
        }
        Ok(folders)
    }
}
