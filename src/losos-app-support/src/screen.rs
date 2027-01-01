//! The guest's own screen, from QEMU's VNC server in its container.

use std::net::IpAddr;

use losos_words::t;

use crate::{guest::Guest, tool::Tool};

/// The screen of a guest. Its port is published nowhere: VNC asks for no
/// password, and every account on this PC reaches 127.0.0.1. It answers on
/// the network Podman gives this person's containers, where only their own
/// programs can be.
pub struct Screen(pub Guest);

impl Screen {
    /// QEMU listens on dockur's port for it, on all of the container's
    /// addresses, from when it starts. Until then dockur only downloads.
    pub fn is_up(&self) -> bool {
        let look = ["nc", "-z", "-w", "1", "127.0.0.1", "5900"];
        Tool::new("podman", ["exec", self.0.name()].into_iter().chain(look))
            .run()
            .is_ok()
    }

    /// Opens it in a window, and stays until that is closed.
    pub fn show(&self) -> Result<(), String> {
        let name = self.0.name();
        let each = "{{range .NetworkSettings.Networks}}{{println .IPAddress}}{{end}}";
        let address = Tool::new("podman", ["inspect", "--format", each, "--", name])
            .read()
            .and_then(|said| Self::first(&said))
            .ok_or_else(|| t!("%{name} is not running", name))?;
        let inside = [
            "unshare",
            "--rootless-netns",
            "remote-viewer",
            "--title",
            name,
        ];
        let screen = format!("vnc://{address}:5900");
        Tool::new("podman", inside.into_iter().chain([screen.as_str()])).run()
    }

    /// The first address `podman inspect` prints, one for each network. A
    /// container that is stopped has an empty one.
    fn first(said: &str) -> Option<IpAddr> {
        said.lines().find_map(|line| line.trim().parse().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_container_has_no_address() {
        let running = Screen::first("10.89.0.2\n\n");
        assert_eq!(running, Some(IpAddr::from([10, 89, 0, 2])));
        assert_eq!(Screen::first("\n\n"), None);
    }
}
