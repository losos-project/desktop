//! What Flatpak lets an app reach, its owner's changes included.

use std::path::{Path, PathBuf};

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
    /// The folder the app is installed in.
    location: PathBuf,
    /// What was changed of them by hand ([`Overrides`]).
    changes: Vec<Self>,
    /// What LosOS changes for this app alone (`nixos/flatpak-exceptions`).
    exception: Option<Box<Self>>,
}

impl Permissions {
    /// What `flatpak info` says of `app`: its metadata with the overrides
    /// of the computer and the person applied.
    pub fn of(tools: &Tools, person: &Person, app: &AppId) -> Result<Self> {
        let asked = [
            "info",
            "--show-origin",
            "--show-location",
            "--show-permissions",
            app.as_str(),
        ];
        let said = tools.output(Tool::Flatpak, &asked)?;
        let (installed, text) = said.split_once('\n').unwrap_or_default();
        let (remote, location) = installed.split_once(' ').unwrap_or_default();
        let permissions = Self::new(text, Overrides::of(person).about(app)).at(location);
        Ok(permissions.with(Overrides::exception(remote, app)))
    }

    pub(crate) fn new(text: impl Into<String>, changes: Vec<Self>) -> Self {
        Self {
            text: text.into(),
            location: PathBuf::new(),
            changes,
            exception: None,
        }
    }

    /// The same, of an app that is installed in the folder `location`.
    pub(crate) fn at(self, location: impl Into<PathBuf>) -> Self {
        Self {
            location: location.into(),
            ..self
        }
    }

    /// The same, with what LosOS changes for the app.
    pub(crate) fn with(self, exception: Option<Self>) -> Self {
        Self {
            exception: exception.map(Box::new),
            ..self
        }
    }

    pub(crate) fn location(&self) -> &Path {
        &self.location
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
        self.lists("devices", "dri") || !self.changed("devices", "!dri")
    }

    /// Whether it wants `device`, which it may not get ([`Self::limits`]).
    pub fn asks(&self, device: &str) -> bool {
        self.lists("devices", device)
    }

    /// Whether `item` was added to `key` by hand, for this app or for all.
    pub fn changed(&self, key: &str, item: &str) -> bool {
        self.changes.iter().any(|change| change.lists(key, item))
    }

    /// Whether LosOS adds `item` to `key` for this app.
    pub fn excepted(&self, key: &str, item: &str) -> bool {
        let exception = self.exception.as_deref();
        exception.is_some_and(|exception| exception.lists(key, item))
    }

    /// Whether a service was allowed by hand, on the bus that `group` is for.
    pub fn allowed(&self, group: &str, service: &str) -> bool {
        let mut names = self.changes.iter().flat_map(|change| change.values(group));
        names.any(|(name, policy)| name == service && matches!(policy, "talk" | "own"))
    }

    /// Whether it knows X11 and nothing else, or wants it as well.
    pub fn x11(&self) -> bool {
        let sockets = |name| self.lists("sockets", name);
        sockets("x11") || (sockets("fallback-x11") && !sockets("wayland"))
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
}

#[cfg(test)]
mod tests;
