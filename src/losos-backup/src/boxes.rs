//! The way to the box, and the box's certificate.
//!
//! On a PC the one machine that talks to LosOS boxes is the LosOS boxes
//! machine, and every other machine reaches a box through it: its
//! `losos-boxes route` takes a connection on port 80 or 443, reads the box
//! it is for from the `Host` header or the TLS server name, and passes it
//! on to that box as it is. The host's `losos-boxes relay` writes the boxes
//! each such machine sees into `/run/losos-boxes/hosts/<machine>`, one
//! `<machine's address> <box>.local` line each. The backups use those
//! files the same way the machines' DNS does for the machines: the box's name
//! goes to that address, so the box's own certificate is what answers.
//!
//! That directory exists on every PC with machines, and is empty while no
//! LosOS boxes machine runs; then a run starts one the person has (and
//! stops it again after), rather than going round it to the box. A system
//! without the directory has no machines and reaches the box by its name,
//! through resolved's mDNS.
//!
//! The box's certificate is self-signed for its `.local` name. It is
//! fetched over plain HTTP when the box is chosen, its fingerprint shown to
//! compare with the box's wizard, and from then on every connection must
//! present exactly that certificate.

use std::{
    net::IpAddr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

mod certificate;
mod machine;
mod tls;

pub use certificate::{fetch_certificate, fingerprint, pem_to_der};
pub use machine::{machine_command, machines, MACHINE_TEMPLATE, MACHINE_WAIT};
pub use tls::{pinned, plain};

/// Where the host's relay names the boxes each LosOS boxes machine sees.
pub const HOSTS_DIR: &str = "/run/losos-boxes/hosts";

/// A box, and the address its connections go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// The box's name, which TLS and `Host` carry.
    pub name: String,
    /// The LosOS boxes machine's address, or the box's own.
    pub address: IpAddr,
    /// The LosOS boxes machine it goes through, if any.
    pub machine: Option<String>,
}

/// Why there is no way to the box now.
#[derive(Debug, PartialEq, Eq)]
pub enum Missing {
    /// This system routes boxes through a LosOS boxes machine, and none
    /// that runs lists the box.
    NotRouted,
    /// The name did not resolve: the box is not on this network.
    NotFound(String),
}

/// The names in a hosts file the relay wrote, each with its address.
pub fn parse_hosts(text: &str) -> impl Iterator<Item = (IpAddr, &str)> {
    text.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        let address = words.next()?.parse().ok()?;
        Some((address, words.next()?))
    })
}

/// A box name as the relay writes it: lowercase, without a trailing dot.
#[must_use]
pub fn normalize(name: &str) -> String {
    name.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// The boxes the running LosOS boxes machines see, as `(box, machine,
/// address)`, or `None` on a system that routes no boxes through one.
#[must_use]
pub fn routed(hosts_dir: &Path) -> Option<Vec<(String, String, IpAddr)>> {
    let entries = std::fs::read_dir(hosts_dir).ok()?;
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let machine = entry.file_name().to_string_lossy().into_owned();
        // The relay writes each file beside the directory and renames it
        // in, but a dot file is never one of its lists.
        if machine.starts_with('.') {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        for (address, name) in parse_hosts(&text) {
            found.push((normalize(name), machine.clone(), address));
        }
    }
    found.sort();
    Some(found)
}

/// The way to `name` now.
///
/// # Errors
/// When no LosOS boxes machine lists the box, or its name does not resolve.
pub fn find(name: &str, hosts_dir: &Path) -> Result<Route, Missing> {
    let name = normalize(name);
    if let Some(boxes) = routed(hosts_dir) {
        return boxes
            .into_iter()
            .find(|(n, _, _)| *n == name)
            .map(|(name, machine, address)| Route {
                name,
                address,
                machine: Some(machine),
            })
            .ok_or(Missing::NotRouted);
    }
    Route::direct(name)
}

/// The boxes to offer on the Backups page: the ones the LosOS boxes
/// machines see, or on a system without them, what `losos-boxes list`
/// finds over mDNS in a few seconds.
#[must_use]
pub fn offered(hosts_dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = match routed(hosts_dir) {
        Some(boxes) => boxes.into_iter().map(|(name, _, _)| name).collect(),
        None => Command::new("losos-boxes")
            .arg("list")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                // `name<TAB>url<TAB>version`, the url being http://<host>/.
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter_map(|l| l.split('\t').nth(1))
                    .filter_map(|url| url.strip_prefix("http://"))
                    .map(|host| normalize(host.trim_end_matches('/')))
                    .collect()
            })
            .unwrap_or_default(),
    };
    names.sort();
    names.dedup();
    names
}

/// Where the relay's hosts files are; `LOSOS_BACKUP_HOSTS_DIR` moves it
/// for tests.
pub fn hosts_dir() -> PathBuf {
    std::env::var_os("LOSOS_BACKUP_HOSTS_DIR").map_or_else(|| HOSTS_DIR.into(), Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_relays_hosts_files() {
        let dir = std::env::temp_dir().join(format!("losos-backup-hosts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(find("mattbox.local", &dir), Err(Missing::NotRouted));
        std::fs::write(
            dir.join("boxes"),
            "192.168.122.40 mattbox.local\n192.168.122.40 other.local\n",
        )
        .unwrap();
        std::fs::write(dir.join(".boxes.partial"), "10.0.0.1 mattbox.local\n").unwrap();
        assert_eq!(
            find("MattBox.local.", &dir),
            Ok(Route {
                name: "mattbox.local".into(),
                address: "192.168.122.40".parse().unwrap(),
                machine: Some("boxes".into()),
            })
        );
        assert_eq!(offered(&dir), ["mattbox.local", "other.local"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
