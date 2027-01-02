//! What is around this process already.

use std::path::{Path, PathBuf};

/// The sandbox this process is in already.
pub(crate) enum Sandbox {
    /// Danube's own, which [`super::sandboxed`] makes.
    Own,
    /// Flatpak's, with WebKit's web processes in sandboxes inside it.
    Flatpak,
}

impl Sandbox {
    pub(crate) fn around() -> Option<Self> {
        if std::env::var_os("DANUBE_SANDBOXED").is_some() {
            Some(Self::Own)
        } else if Path::new("/.flatpak-info").exists() {
            Some(Self::Flatpak)
        } else {
            None
        }
    }

    /// Where danube-keys listens for a Flatpak's security key requests, if the
    /// system runs it. Danube's own sandbox is told by its launcher.
    pub(crate) fn keys() -> Option<PathBuf> {
        let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
        let socket = runtime.join("danube-keys/socket");
        (matches!(Self::around(), Some(Self::Flatpak)) && socket.exists()).then_some(socket)
    }
}
