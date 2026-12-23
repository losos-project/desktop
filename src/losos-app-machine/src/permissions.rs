//! What Flatpak lets an app reach, its owner's changes included.

use miette::Result;

use crate::names::AppId;
use crate::tool::{Tool, Tools};

/// The desktop's services an app may be let to talk to. Any other name in
/// its permissions stays out of reach: several of them, such as Flatpak's
/// own and systemd's, start programs on the host for whoever asks.
#[derive(Clone, Copy)]
enum Service {
    Inhibit,
    Notifications,
    PowerManagement,
    ScreenSaver,
    Tray,
}

impl Service {
    const fn all() -> [Self; 5] {
        [
            Self::Inhibit,
            Self::Notifications,
            Self::PowerManagement,
            Self::ScreenSaver,
            Self::Tray,
        ]
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Inhibit => "org.gnome.SessionManager",
            Self::Notifications => "org.freedesktop.Notifications",
            Self::PowerManagement => "org.freedesktop.PowerManagement",
            Self::ScreenSaver => "org.freedesktop.ScreenSaver",
            Self::Tray => "org.kde.StatusNotifierWatcher",
        }
    }
}

/// An app's permissions, as Flatpak prints them.
#[derive(Debug)]
pub struct Permissions {
    /// The keyfile itself, which the portals read too.
    pub text: String,
}

impl Permissions {
    /// What `flatpak info` says of `app`: its metadata with the overrides
    /// of the computer and the person applied.
    pub fn of(tools: &Tools, app: &AppId) -> Result<Self> {
        let text = tools.output(Tool::Flatpak, &["info", "--show-permissions", app.as_str()])?;
        Ok(Self { text })
    }

    /// Whether it may use the network.
    pub fn network(&self) -> bool {
        self.lists("shared", "network")
    }

    /// Whether it may play and record sound.
    pub fn sound(&self) -> bool {
        self.lists("sockets", "pulseaudio")
    }

    /// The desktop's services it may talk to.
    pub fn services(&self) -> impl Iterator<Item = &'static str> {
        let allowed = |service: &Service| {
            self.values("Session Bus Policy")
                .any(|(name, policy)| name == service.name() && matches!(policy, "talk" | "own"))
        };
        let services = Service::all().into_iter().filter(allowed);
        services.map(Service::name).collect::<Vec<_>>().into_iter()
    }

    fn lists(&self, key: &str, item: &str) -> bool {
        self.values("Context")
            .filter(|(name, _)| *name == key)
            .any(|(_, items)| items.split(';').any(|i| i == item))
    }

    /// The keys and values of one group.
    fn values(&self, group: &str) -> impl Iterator<Item = (&str, &str)> {
        let header = format!("[{group}]");
        self.text
            .lines()
            .skip_while(move |line| *line != header)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split_once('='))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_flatpak_prints() {
        let text = "[Context]\nshared=network;ipc;\nsockets=wayland;pulseaudio;\n\n[Session Bus Policy]\norg.freedesktop.Notifications=talk\norg.freedesktop.Flatpak=talk\norg.kde.StatusNotifierWatcher=none\n";
        let permissions = Permissions { text: text.into() };
        assert!(permissions.network());
        assert!(permissions.sound());
        let services: Vec<_> = permissions.services().collect();
        assert_eq!(services, ["org.freedesktop.Notifications"]);
    }

    #[test]
    fn nothing_is_given_that_is_not_listed() {
        let permissions = Permissions {
            text: "[Context]\nshared=ipc;\n[Other]\nsockets=pulseaudio;\n".into(),
        };
        assert!(!permissions.network());
        assert!(!permissions.sound());
        assert_eq!(permissions.services().count(), 0);
    }
}
