//! What an app that runs without a machine does not get, whatever it asks
//! for. What the person gives it by hand (`flatpak override`), it has.

use crate::names::AppId;
use crate::permissions::Permissions;

/// What Flatpak can hand an app that leads out of its sandbox. Files are not
/// here: nixos/modules/flatpak-sandbox.nix takes those for every app, and
/// the person can give an app some of them again.
#[derive(Clone, Copy)]
enum Taken {
    Device(&'static str),
    Feature(&'static str),
    Socket(&'static str),
}

impl Taken {
    const fn all() -> [Self; 12] {
        [
            // The whole of `/dev`, and the parts of it with a name.
            Self::Device("all"),
            Self::Device("input"),
            Self::Device("kvm"),
            Self::Device("shm"),
            Self::Device("usb"),
            // Looking into other programs.
            Self::Feature("devel"),
            // The buses unfiltered, and the person's keys and printers.
            Self::Socket("session-bus"),
            Self::Socket("system-bus"),
            Self::Socket("ssh-auth"),
            Self::Socket("gpg-agent"),
            Self::Socket("pcsc"),
            Self::Socket("cups"),
        ]
    }

    /// Whether the person gave it to the app.
    fn given(self, permissions: &Permissions) -> bool {
        match self {
            Self::Device(name) => permissions.changed("devices", name),
            Self::Feature(name) => permissions.changed("features", name),
            Self::Socket(name) => permissions.changed("sockets", name),
        }
    }

    fn option(self) -> String {
        match self {
            Self::Device(name) => format!("--nodevice={name}"),
            Self::Feature(name) => format!("--disallow={name}"),
            Self::Socket(name) => format!("--nosocket={name}"),
        }
    }
}

impl Permissions {
    /// Whether the person gave the app game pads, and all else in
    /// `/dev/input`.
    pub fn pads(&self) -> bool {
        let given = |device| Taken::Device(device).given(self);
        given("all") || given("input")
    }

    /// The options of `flatpak run` that take it. Flatpak's portal gives
    /// them to the sandboxes the app starts as well.
    pub fn limits(&self, app: &AppId) -> Vec<String> {
        let taken = Taken::all().into_iter().filter(|taken| !taken.given(self));
        let mut limits: Vec<_> = taken.map(Taken::option).collect();
        if self.graphics() {
            limits.push("--device=dri".into());
        }
        // `/dev/input`, which `Inside` empties. Some apps that look there for
        // game pads end when there is no such folder.
        if self.asks("all") || self.asks("input") {
            limits.push("--device=input".into());
        }
        let services: Vec<_> = self.services().collect();
        let names = self.values("Session Bus Policy").map(|(name, _)| name);
        let owned: Vec<_> = self.owned(app).collect();
        // Players, which other apps may show and stop, and take the names of.
        let player = |name: &str| name.starts_with("org.mpris.MediaPlayer2.");
        let kept = |name: &str| services.contains(&name) || owned.contains(&name) || player(name);
        let names = names.filter(|name| !kept(name) && !self.allowed("Session Bus Policy", name));
        limits.extend(names.map(|name| format!("--no-talk-name={name}")));
        let names = self.values("System Bus Policy").map(|(name, _)| name);
        let names = names.filter(|name| !self.allowed("System Bus Policy", name));
        limits.extend(names.map(|name| format!("--system-no-talk-name={name}")));
        limits
    }
}

#[cfg(test)]
mod tests;
