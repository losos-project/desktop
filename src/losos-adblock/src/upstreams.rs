//! Whom the forwarder asks: the servers the networks handed out, or the
//! ones that replace them.

use std::fs;
use std::net::{IpAddr, SocketAddr, SocketAddrV6};
use std::path::Path;
use std::process::{Command, Stdio};

use nix::net::if_::if_nametoindex;
use tracing::debug;

/// Where resolved lists the servers it uses, for a system without
/// NetworkManager.
const RESOLV_CONF: &str = "/run/systemd/resolve/resolv.conf";
/// Servers that replace every network's while the file is there, in
/// resolv.conf's `nameserver` lines: schizo mode's Tor gateway
/// (nixos/modules/schizo.nix), past which no other server is reachable.
const OVERRIDE: &str = "/run/losos-adblock/upstreams";
/// There, empty, while `OVERRIDE`'s servers must be the only ones asked,
/// encrypted DNS's included (`Switch`).
pub const FORCED: &str = "/run/losos-adblock/upstreams-forced";

/// A server's address from its text, `ip` or `ip%link`, minus resolved's
/// own stubs and us.
fn server(text: &str, link: Option<&str>, own: &[SocketAddr]) -> Option<SocketAddr> {
    let (ip, link) = match text.split_once('%') {
        Some((ip, link)) => (ip, Some(link)),
        None => (text, link),
    };
    let addr = match ip.parse::<IpAddr>().ok()? {
        // A link-local IPv6 server is only reachable through its link.
        IpAddr::V6(v6) if v6.segments()[0] & 0xffc0 == 0xfe80 => {
            let name = std::ffi::CString::new(link?).ok()?;
            // 0, no link, when there is none of that name.
            let index = if_nametoindex(name.as_c_str()).unwrap_or(0);
            SocketAddr::V6(SocketAddrV6::new(v6, 53, 0, index))
        }
        ip => SocketAddr::new(ip, 53),
    };
    let stub = matches!(addr.ip(), IpAddr::V4(v4) if v4.octets()[..3] == [127, 0, 0] && matches!(v4.octets()[3], 53 | 54));
    (!stub && !own.iter().any(|o| o.ip() == addr.ip())).then_some(addr)
}

/// The servers in a resolv.conf, minus resolved's own stubs and us.
fn upstreams(text: &str, own: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(text) = line.trim().strip_prefix("nameserver") else {
            continue;
        };
        match server(text.trim(), None, own) {
            Some(addr) if !out.contains(&addr) => out.push(addr),
            _ => {}
        }
    }
    out
}

/// The servers in `nmcli -t -f GENERAL.DEVICE,IP4.DNS,IP6.DNS device show`,
/// each device's after its `GENERAL.DEVICE` line, minus us. Terse output
/// escapes a colon in a value, as in every IPv6 address, with a backslash.
fn nm_upstreams(text: &str, own: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut out = Vec::new();
    let mut device = String::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.replace("\\:", ":").replace("\\\\", "\\");
        if key == "GENERAL.DEVICE" {
            device = value;
        } else if key.starts_with("IP4.DNS[") || key.starts_with("IP6.DNS[") {
            match server(&value, Some(&device), own) {
                Some(addr) if !out.contains(&addr) => out.push(addr),
                _ => {}
            }
        }
    }
    out
}

/// The servers to ask, when `FORCED` leaves no choice: those `OVERRIDE`
/// names as it is now, and none if it cannot be read. `None` while the
/// choice is free.
pub fn forced(own: &[SocketAddr]) -> Option<Vec<SocketAddr>> {
    forced_by(Path::new(FORCED), Path::new(OVERRIDE), own)
}

fn forced_by(mark: &Path, servers: &Path, own: &[SocketAddr]) -> Option<Vec<SocketAddr>> {
    // Only a mark that is certainly not there lifts it.
    if matches!(mark.try_exists(), Ok(false)) {
        return None;
    }
    let text = fs::read_to_string(servers).unwrap_or_default();
    Some(upstreams(&text, own))
}

pub fn load_upstreams(own: &[SocketAddr]) -> Vec<SocketAddr> {
    if let Ok(text) = fs::read_to_string(OVERRIDE) {
        let found = upstreams(&text, own);
        debug!(?found, "upstream servers, from {OVERRIDE}");
        return found;
    }
    // NetworkManager knows each network's servers. Without it, resolved's
    // resolv.conf lists them, and outside a resolved system /etc/resolv.conf
    // does; under resolved that names only the stub, which is skipped.
    let nmcli = Command::new("nmcli")
        .args([
            "-t",
            "-f",
            "GENERAL.DEVICE,IP4.DNS,IP6.DNS",
            "device",
            "show",
        ])
        .stderr(Stdio::null())
        .output();
    let found = match nmcli {
        Ok(out) if out.status.success() => nm_upstreams(&String::from_utf8_lossy(&out.stdout), own),
        _ => {
            let text = fs::read_to_string(RESOLV_CONF)
                .or_else(|_| fs::read_to_string("/etc/resolv.conf"))
                .unwrap_or_default();
            upstreams(&text, own)
        }
    };
    debug!(?found, "upstream servers");
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_servers_are_the_only_ones() {
        let dir = std::env::temp_dir().join(format!("losos-adblock-forced-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (mark, servers) = (dir.join("forced"), dir.join("upstreams"));
        fs::write(&servers, "nameserver 10.152.152.10\n").unwrap();
        assert_eq!(forced_by(&mark, &servers, &[]), None);
        fs::write(&mark, "").unwrap();
        let gateway = "10.152.152.10:53".parse().unwrap();
        assert_eq!(forced_by(&mark, &servers, &[]), Some(vec![gateway]));
        // Nobody to ask is not a reason to ask somebody else.
        fs::remove_file(&servers).unwrap();
        assert_eq!(forced_by(&mark, &servers, &[]), Some(Vec::new()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_networkmanagers_servers() {
        let own: Vec<SocketAddr> = vec!["169.254.153.53:53".parse().unwrap()];
        let text = "GENERAL.DEVICE:eth0\nIP4.DNS[1]:192.168.1.1\nIP4.DNS[2]:192.168.1.1\nIP6.DNS[1]:2001\\:db8\\:\\:1\n\nGENERAL.DEVICE:adblock0\nIP4.DNS[1]:169.254.153.53\n\nGENERAL.DEVICE:lo\n";
        let found = nm_upstreams(text, &own);
        assert_eq!(
            found,
            vec![
                "192.168.1.1:53".parse::<SocketAddr>().unwrap(),
                "[2001:db8::1]:53".parse::<SocketAddr>().unwrap()
            ]
        );
    }

    #[test]
    fn reads_resolveds_servers() {
        let own: Vec<SocketAddr> = vec!["127.0.0.153:53".parse().unwrap()];
        let text = "# generated\nnameserver 127.0.0.153\nnameserver 192.168.1.1\nnameserver 127.0.0.53\nnameserver 2001:db8::1\nnameserver 192.168.1.1\nsearch lan\n";
        let found = upstreams(text, &own);
        assert_eq!(
            found,
            vec![
                "192.168.1.1:53".parse::<SocketAddr>().unwrap(),
                "[2001:db8::1]:53".parse::<SocketAddr>().unwrap()
            ]
        );
    }
}
