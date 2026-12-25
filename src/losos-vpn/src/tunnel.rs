//! The tunnel in sys-vpn: making it, keeping it up, and nowhere to go
//! while it is down.

use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use miette::{miette, IntoDiagnostic, Result, WrapErr};
use tracing::{info, warn};

use losos_vpn::Tunnel;

/// The tunnel's interface in sys-vpn.
const LINK: &str = "wg0";
/// The table the inside's connections take: the tunnel, or nowhere. Also
/// the mark the tunnel's own packets carry, which keeps them out of it.
const TABLE: u32 = 51820;
/// The inside card's name in sys-vpn (nixos/guest/vpn.nix).
const INSIDE: &str = "inside";
/// A handshake older than this means the tunnel is gone: WireGuard
/// rekeys every two minutes while traffic flows, and the keepalive keeps
/// it flowing.
const STALE: Duration = Duration::from_secs(180);

fn ip(args: &[&str]) -> bool {
    Command::new("ip")
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The endpoint's IPv4 address, asked of the network machine's resolver
/// through the uplink. None while it cannot say.
fn resolve(tunnel: &Tunnel) -> Option<Ipv4Addr> {
    if let Ok(ip) = tunnel.peer.host.parse::<Ipv4Addr>() {
        return Some(ip);
    }
    let found = (tunnel.peer.host.as_str(), tunnel.peer.port)
        .to_socket_addrs()
        .ok()?
        .find_map(|a| match a {
            SocketAddr::V4(v4) => Some(*v4.ip()),
            SocketAddr::V6(_) => None,
        });
    if found.is_none() {
        warn!(host = %tunnel.peer.host, "no IPv4 address");
    }
    found
}

/// The tunnel, from nothing: the interface, its keys and peer, its
/// addresses, and the inside's route into it.
fn tunnel_up(tunnel: &Tunnel, endpoint: Ipv4Addr) -> Result<()> {
    ip(&["link", "del", LINK]);
    if !ip(&["link", "add", LINK, "type", "wireguard"]) {
        return Err(miette!("cannot make {LINK}"));
    }
    let mut wg = Command::new("wg")
        .args(["setconf", LINK, "/dev/stdin"])
        .stdin(Stdio::piped())
        .spawn()
        .into_diagnostic()?;
    if let Some(mut stdin) = wg.stdin.take() {
        stdin
            .write_all(tunnel.wg_config(endpoint, TABLE).as_bytes())
            .into_diagnostic()?;
    }
    if !wg.wait().into_diagnostic()?.success() {
        return Err(miette!("wg setconf failed"));
    }
    for (addr, prefix) in &tunnel.addresses {
        ip(&[
            "-4",
            "addr",
            "add",
            &format!("{addr}/{prefix}"),
            "dev",
            LINK,
        ]);
    }
    let mtu = tunnel.mtu.unwrap_or(1420).to_string();
    if !ip(&["link", "set", LINK, "mtu", &mtu, "up"]) {
        return Err(miette!("cannot bring {LINK} up"));
    }
    let table = TABLE.to_string();
    if !ip(&[
        "-4", "route", "replace", "default", "dev", LINK, "table", &table,
    ]) {
        return Err(miette!("cannot route through {LINK}"));
    }
    Ok(())
}

/// What the inside's connections take while the tunnel is down: nowhere.
/// Set once; the tunnel's own default route comes ahead of it.
fn kill_switch() {
    let table = TABLE.to_string();
    ip(&[
        "-4",
        "route",
        "replace",
        "unreachable",
        "default",
        "metric",
        "4096",
        "table",
        &table,
    ]);
    while ip(&["-4", "rule", "del", "pref", "100"]) {}
    ip(&[
        "-4", "rule", "add", "pref", "100", "iif", INSIDE, "lookup", &table,
    ]);
}

/// Seconds since the last handshake, if there was one.
fn last_handshake() -> Option<u64> {
    let out = Command::new("wg")
        .args(["show", LINK, "latest-handshakes"])
        .output()
        .ok()?;
    let at: u64 = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    (at > 0).then(|| now.saturating_sub(at))
}

pub fn up(file: &Path) -> Result<()> {
    let text = std::fs::read_to_string(file)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot read {}", file.display()))?;
    let tunnel = Tunnel::parse(&text).map_err(|e| miette!("{}: {e}", file.display()))?;
    kill_switch();
    let mut since: Option<Instant> = None;
    loop {
        let fresh = last_handshake().is_some_and(|age| age < STALE.as_secs());
        let young = since.is_some_and(|s| s.elapsed() < STALE);
        if !fresh && !young {
            // Gone, or never there: a new tunnel, to the endpoint's
            // address as it is now.
            match resolve(&tunnel) {
                Some(endpoint) => match tunnel_up(&tunnel, endpoint) {
                    Ok(()) => {
                        info!(%endpoint, "tunnel up");
                        since = Some(Instant::now());
                    }
                    Err(e) => {
                        warn!("{e}");
                        ip(&["link", "del", LINK]);
                    }
                },
                None => {
                    ip(&["link", "del", LINK]);
                }
            }
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}
