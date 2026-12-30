//! The names an app takes on the session bus.

use crate::permissions::Permissions;

/// Where the desktop's services have their names. An app that took one
/// could pass for it, and would be told what others tell that service.
#[derive(Clone, Copy)]
enum Reserved {
    Accessibility,
    Canonical,
    Derisk,
    Desktops,
    Gnome,
    Gtk,
    Kde,
    Losos,
    Settings,
}

impl Reserved {
    const fn all() -> [Self; 9] {
        [
            Self::Accessibility,
            Self::Canonical,
            Self::Derisk,
            Self::Desktops,
            Self::Gnome,
            Self::Gtk,
            Self::Kde,
            Self::Losos,
            Self::Settings,
        ]
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Accessibility => "org.a11y",
            Self::Canonical => "com.canonical",
            Self::Derisk => "org.derisk",
            Self::Desktops => "org.freedesktop",
            Self::Gnome => "org.gnome",
            Self::Gtk => "org.gtk",
            Self::Kde => "org.kde",
            Self::Losos => "org.losos",
            Self::Settings => "ca.desrt",
        }
    }

    /// Whether `name`, which may end in `.*`, reaches in here.
    fn has(self, name: &str) -> bool {
        let within = |name: &str, of: &str| {
            let rest = name.strip_prefix(of);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        let stem = name.strip_suffix(".*").unwrap_or(name);
        within(stem, self.name()) || (stem != name && within(self.name(), stem))
    }
}

impl Permissions {
    /// The names that are the app's to take besides its ID, which Flatpak
    /// gives it anyway. Some apps do not open without: Proton VPN's is
    /// `proton.vpn.app.gtk`. The keyboard's keys find a player by its name.
    pub fn owned(&self) -> impl Iterator<Item = &str> {
        self.values("Session Bus Policy")
            .filter(|(_, policy)| *policy == "own")
            .map(|(name, _)| name)
            .filter(|name| !Reserved::all().iter().any(|part| part.has(name)))
    }
}

#[cfg(test)]
mod tests;
