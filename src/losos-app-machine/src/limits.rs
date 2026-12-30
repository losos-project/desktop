//! What an app that runs without a machine does not get, whatever its
//! permissions say.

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

    fn option(self) -> String {
        match self {
            Self::Device(name) => format!("--nodevice={name}"),
            Self::Feature(name) => format!("--disallow={name}"),
            Self::Socket(name) => format!("--nosocket={name}"),
        }
    }
}

impl Permissions {
    /// The options of `flatpak run` that take it. Flatpak's portal gives
    /// them to the sandboxes the app starts as well.
    pub fn limits(&self) -> Vec<String> {
        let mut limits: Vec<_> = Taken::all().into_iter().map(Taken::option).collect();
        if self.graphics() {
            limits.push("--device=dri".into());
        }
        let services: Vec<_> = self.services().collect();
        let names = self.values("Session Bus Policy").map(|(name, _)| name);
        // A player's name is how the keyboard's keys reach it.
        let harmless =
            |name: &str| services.contains(&name) || name.starts_with("org.mpris.MediaPlayer2.");
        let names = names.filter(|name| !harmless(name));
        limits.extend(names.map(|name| format!("--no-talk-name={name}")));
        let names = self.values("System Bus Policy").map(|(name, _)| name);
        limits.extend(names.map(|name| format!("--system-no-talk-name={name}")));
        limits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(text: &str) -> Vec<String> {
        Permissions::read(text).limits()
    }

    #[test]
    fn only_the_desktops_services_are_left_of_the_bus() {
        let limits = limits(
            "[Session Bus Policy]\norg.freedesktop.Flatpak=talk\norg.freedesktop.Notifications=talk\norg.kde.*=own\norg.mpris.MediaPlayer2.vlc=own\n\n[System Bus Policy]\norg.freedesktop.UDisks2=talk\n",
        );
        let names: Vec<_> = limits.iter().filter(|l| l.contains("talk-name")).collect();
        assert_eq!(
            names,
            [
                "--no-talk-name=org.freedesktop.Flatpak",
                "--no-talk-name=org.kde.*",
                "--system-no-talk-name=org.freedesktop.UDisks2"
            ]
        );
    }

    #[test]
    fn an_app_gets_the_card_and_no_other_device() {
        let all = limits("[Context]\ndevices=all;\n");
        let taken = all.iter().position(|limit| limit == "--nodevice=all");
        let given = all.iter().position(|limit| limit == "--device=dri");
        assert!(taken.unwrap() < given.unwrap());
        let mut permissions = Permissions::read("[Context]\n");
        assert!(permissions.limits().contains(&"--device=dri".into()));
        permissions.no_card = true;
        assert!(!permissions.limits().contains(&"--device=dri".into()));
    }
}
