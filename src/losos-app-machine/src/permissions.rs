//! What Flatpak lets an app reach, its owner's changes included.

use miette::Result;

use crate::names::AppId;
use crate::overrides::Overrides;
use crate::person::Person;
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
    /// Whether the graphics card was taken from the app ([`Overrides`]).
    pub no_card: bool,
}

impl Permissions {
    /// What `flatpak info` says of `app`: its metadata with the overrides
    /// of the computer and the person applied.
    pub fn of(tools: &Tools, person: &Person, app: &AppId) -> Result<Self> {
        let text = tools.output(Tool::Flatpak, &["info", "--show-permissions", app.as_str()])?;
        let mut permissions = Self {
            text,
            no_card: false,
        };
        let asks = permissions.lists("devices", "dri");
        permissions.no_card = !asks && Overrides::of(person).take_card(app);
        Ok(permissions)
    }

    /// Whether it may use the network.
    pub fn network(&self) -> bool {
        self.lists("shared", "network")
    }

    /// Whether it may play and record sound.
    pub fn sound(&self) -> bool {
        self.lists("sockets", "pulseaudio")
    }

    /// Whether it may draw on the graphics card: every app may, asked for or
    /// not, until the person says otherwise.
    pub fn graphics(&self) -> bool {
        !self.no_card
    }

    /// Whether it knows X11 and nothing else, or wants it as well.
    pub fn x11(&self) -> bool {
        let sockets = |name| self.lists("sockets", name);
        sockets("x11") || (sockets("fallback-x11") && !sockets("wayland"))
    }

    /// Whether the person wants it in a machine of its own:
    /// `flatpak override --user --env=LOSOS_APP_MACHINE=1 <app>`.
    pub fn machine(&self) -> bool {
        self.values("Environment")
            .any(|(name, value)| name == "LOSOS_APP_MACHINE" && value == "1")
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
    pub fn values(&self, group: &str) -> impl Iterator<Item = (&str, &str)> {
        let header = format!("[{group}]");
        self.text
            .lines()
            .skip_while(move |line| *line != header)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .filter_map(|line| line.split_once('='))
    }

    #[cfg(test)]
    pub fn read(text: &str) -> Self {
        Self {
            text: text.into(),
            no_card: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_flatpak_prints() {
        let text = "[Context]\nshared=network;ipc;\nsockets=wayland;pulseaudio;\ndevices=dri;\n\n[Session Bus Policy]\norg.freedesktop.Notifications=talk\norg.freedesktop.Flatpak=talk\norg.kde.StatusNotifierWatcher=none\n";
        let permissions = Permissions::read(text);
        assert!(permissions.network());
        assert!(permissions.sound());
        assert!(permissions.graphics());
        let services: Vec<_> = permissions.services().collect();
        assert_eq!(services, ["org.freedesktop.Notifications"]);
    }

    #[test]
    fn x11_is_for_apps_that_use_it() {
        let of = |sockets| Permissions::read(&format!("[Context]\nsockets={sockets}\n"));
        assert!(of("x11;wayland;").x11());
        assert!(of("fallback-x11;").x11());
        assert!(!of("wayland;fallback-x11;").x11());
    }

    #[test]
    fn a_machine_is_what_the_person_asks_for() {
        let of = |value| {
            Permissions::read(&format!(
                "[Context]\n\n[Environment]\nLOSOS_APP_MACHINE={value}\n"
            ))
        };
        assert!(of("1").machine());
        assert!(!of("0").machine());
        assert!(!of("1").x11());
    }

    #[test]
    fn nothing_is_given_that_is_not_listed() {
        let permissions =
            Permissions::read("[Context]\nshared=ipc;\n[Other]\nsockets=pulseaudio;\n");
        assert!(!permissions.network());
        assert!(!permissions.sound());
        assert_eq!(permissions.services().count(), 0);
    }
}
