//! Addresses: udhcpc for each card, its hook, and the leases that the hook
//! writes down for the daemon.

use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};

use tracing::warn;

use super::files::read;
use super::link::Kind;
use super::programs::ip;
use super::State;

/// Where udhcpc's leases are written, one file per card.
pub(super) const DHCP_DIR: &str = "/run/losos-netd/dhcp";

pub(super) fn spawn_dhcp(name: &str) -> Option<Child> {
    // udhcpc runs the hook with the event as its one argument; the hook is
    // this program, which writes the lease where the daemon reads it.
    // No host name is sent, in or out of schizo mode.
    Command::new("udhcpc")
        .args([
            "-f",
            "-i",
            name,
            "-s",
            "/run/losos-netd/dhcp-hook",
            "-t",
            "4",
            "-A",
            "3",
        ])
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| warn!(name, error = %e, "cannot start udhcpc"))
        .ok()
}

/// udhcpc's hook: applies a lease and writes it down for the daemon.
pub fn dhcp_hook(event: &str) -> io::Result<()> {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let iface = env("interface");
    if iface.is_empty() || iface.contains('/') {
        return Err(io::Error::other("no interface"));
    }
    let file = Path::new(DHCP_DIR).join(&iface);
    match event {
        "deconfig" => {
            ip(&["-4", "addr", "flush", "dev", &iface]);
            ip(&["link", "set", "dev", &iface, "up"]);
            let _ = std::fs::remove_file(&file);
        }
        "bound" | "renew" => {
            let address = format!("{}/{}", env("ip"), env("mask"));
            ip(&["-4", "addr", "flush", "dev", &iface]);
            ip(&["-4", "addr", "add", &address, "dev", &iface]);
            let metric = if Path::new(&format!("/sys/class/net/{iface}/wireless")).exists() {
                "600"
            } else {
                "100"
            };
            for router in env("router").split_whitespace().take(1) {
                ip(&[
                    "-4", "route", "replace", "default", "via", router, "dev", &iface, "metric",
                    metric,
                ]);
            }
            let partial = file.with_extension("new");
            std::fs::write(
                &partial,
                format!(
                    "ip={}\nrouter={}\ndns={}\n",
                    env("ip"),
                    env("router"),
                    env("dns")
                ),
            )?;
            std::fs::rename(&partial, &file)?;
        }
        _ => {}
    }
    Ok(())
}

impl State {
    /// What each card's lease says, from the DHCP hook's files.
    pub(super) fn read_leases(&mut self) {
        let mut changes = Vec::new();
        for (name, link) in &mut self.links {
            if link.kind == Kind::Static {
                continue;
            }
            let lease = read(Path::new(DHCP_DIR).join(name));
            let address = lease.as_deref().and_then(|l| {
                l.lines()
                    .find_map(|line| line.strip_prefix("ip="))
                    .map(str::to_owned)
            });
            if address != link.ipv4 {
                changes.push(match &address {
                    Some(a) => format!("{name}: connected, {a}"),
                    None => format!("{name}: no address"),
                });
                link.ipv4 = address;
            }
        }
        for change in changes {
            self.changed(change);
        }
    }
}
