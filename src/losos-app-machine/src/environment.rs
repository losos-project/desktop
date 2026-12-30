//! What of the launcher's environment an app gets.

use std::ffi::OsString;

/// Flatpak hands an app all of its environment, and a terminal's often has
/// keys and passwords in it. This is what Flatpak and the desktop need.
#[derive(Debug)]
pub struct Environment;

impl Environment {
    const fn names() -> [&'static str; 14] {
        [
            "AT_SPI_BUS_ADDRESS",
            "COLORTERM",
            "DBUS_SESSION_BUS_ADDRESS",
            "DBUS_SYSTEM_BUS_ADDRESS",
            "DESKTOP_SESSION",
            "DESKTOP_STARTUP_ID",
            "HOME",
            "LANG",
            "LANGUAGE",
            "LOGNAME",
            "TERM",
            "TZ",
            "USER",
            "WAYLAND_DISPLAY",
        ]
    }

    const fn families() -> [&'static str; 4] {
        ["FLATPAK_", "LC_", "XCURSOR_", "XDG_"]
    }

    fn keeps(name: &str) -> bool {
        let mut families = Self::families().into_iter();
        Self::names().contains(&name) || families.any(|family| name.starts_with(family))
    }

    pub fn kept() -> impl Iterator<Item = (OsString, OsString)> {
        std::env::vars_os().filter(|(name, _)| name.to_str().is_some_and(Self::keeps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_told_of_the_desktop_and_not_of_keys() {
        for kept in ["LC_TIME", "WAYLAND_DISPLAY", "XDG_ACTIVATION_TOKEN"] {
            assert!(Environment::keeps(kept));
        }
        for hidden in ["GITHUB_TOKEN", "SSH_AUTH_SOCK", "DISPLAY", "PULSE_SERVER"] {
            assert!(!Environment::keeps(hidden));
        }
    }
}
