//! What has to run before the sandbox is made, as the sandbox shows its
//! sockets or files.

use danube_webkit::{Bus, Var};

/// A service of the session.
#[derive(Clone, Copy, Debug)]
pub(super) enum Service {
    Accessibility,
    Documents,
}

impl Service {
    /// Starts it, unless it runs: D-Bus does so on the first call to it.
    pub(super) fn start(self) -> Result<(), String> {
        let (name, path, method) = match self {
            Self::Accessibility => ("org.a11y.Bus", "/org/a11y/bus", "GetAddress"),
            Self::Documents => (
                "org.freedesktop.portal.Documents",
                "/org/freedesktop/portal/documents",
                "GetMountPoint",
            ),
        };
        // The interface has the service's name.
        let nothing = Var::Tuple(Vec::new());
        Bus::session()?.call_sync(name, path, name, method, &nothing)?;
        Ok(())
    }
}
