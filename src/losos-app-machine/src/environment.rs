//! What of the launcher's environment an app gets.

use std::ffi::OsString;

use crate::drawing::Drawing;

/// Flatpak hands an app all of its environment, and a terminal's often has
/// keys and passwords in it. This is what Flatpak and the desktop need.
#[derive(Debug)]
pub struct Environment;

impl Environment {
    const fn names() -> [&'static str; 15] {
        [
            "AT_SPI_BUS_ADDRESS",
            "COLORTERM",
            "DBUS_SESSION_BUS_ADDRESS",
            "DBUS_SYSTEM_BUS_ADDRESS",
            "DESKTOP_SESSION",
            "DESKTOP_STARTUP_ID",
            Drawing::variable(),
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
mod tests;
