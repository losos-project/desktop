//! The WireGuard tunnel to the exit: this machine's key, the link and its
//! handshakes.

use std::io::Read;
use std::net::IpAddr;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use losos_netd::edge::{Enrolled, LINK, TABLE};
use tracing::info;

use super::routes::ip;
use crate::daemon::run_quiet;

/// A WireGuard handshake older than this means the tunnel is gone.
const STALE: u64 = 180;

/// This machine's WireGuard key, made once on its state disk, and its
/// public half. The private one never leaves the machine.
pub(super) fn public_key(state: &Path) -> Result<String, String> {
    let file = state.join("edge.key");
    if !file.exists() {
        let key = output("wg", &["genkey"], None)?;
        let _ = std::fs::create_dir_all(state);
        let partial = state.join("edge.key.new");
        std::fs::write(&partial, format!("{key}\n"))
            .and_then(|()| {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o600))
            })
            .and_then(|()| std::fs::rename(&partial, &file))
            .map_err(|e| format!("cannot keep the WireGuard key: {e}"))?;
    }
    let key = std::fs::read(&file).map_err(|e| format!("cannot read the WireGuard key: {e}"))?;
    output("wg", &["pubkey"], Some(&key))
}

fn output(program: &str, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if let Some(input) = input {
        use std::io::Write;
        let _ = child.stdin.take().map(|mut s| s.write_all(input));
    }
    drop(child.stdin.take());
    let mut text = String::new();
    let _ = child.stdout.take().map(|mut s| s.read_to_string(&mut text));
    match child.wait() {
        Ok(s) if s.success() => Ok(text.trim().to_owned()),
        _ => Err(format!("{program} {} failed", args.join(" "))),
    }
}

/// The tunnel, made afresh for `enrolled`, and the host's table pointed
/// into it.
pub(super) fn tunnel_up(
    state: &Path,
    enrolled: &Enrolled,
    address: IpAddr,
    port: u16,
) -> Result<(), String> {
    ip(&["link", "del", LINK]);
    if !ip(&["link", "add", LINK, "type", "wireguard"]) {
        return Err("cannot make the WireGuard link (no wireguard module?)".to_owned());
    }
    let endpoint = match address {
        IpAddr::V4(a) => format!("{a}:{port}"),
        IpAddr::V6(a) => format!("[{a}]:{port}"),
    };
    let key = state.join("edge.key");
    let allowed = enrolled.allowed_ips.join(",");
    let ok = run_quiet(
        "wg",
        &[
            "set",
            LINK,
            "private-key",
            &key.to_string_lossy(),
            "peer",
            &enrolled.server_public_key,
            "endpoint",
            &endpoint,
            "allowed-ips",
            &allowed,
            "persistent-keepalive",
            "25",
        ],
    ) && ip(&["-4", "addr", "replace", &enrolled.address, "dev", LINK])
        // Loose: the edge's answers come back on the tunnel from addresses
        // the main table routes out of a card, which strict checking drops.
        && std::fs::write(format!("/proc/sys/net/ipv4/conf/{LINK}/rp_filter"), "2").is_ok()
        && ip(&["link", "set", LINK, "up"])
        && ip(&[
            "-4",
            "route",
            "replace",
            "default",
            "dev",
            LINK,
            "table",
            &TABLE.to_string(),
        ]);
    if ok {
        info!(%endpoint, "the tunnel to the edge is up");
        Ok(())
    } else {
        ip(&["link", "del", LINK]);
        Err("cannot set the tunnel up".to_owned())
    }
}

/// The last handshake with the edge is recent, or the tunnel is too new to
/// have one yet.
pub(super) fn handshake_fresh() -> bool {
    let Ok(text) = output("wg", &["show", LINK, "latest-handshakes"], None) else {
        return false;
    };
    let Some(at) = text
        .split_whitespace()
        .nth(1)
        .and_then(|t| t.parse::<u64>().ok())
    else {
        return true;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    at == 0 || now.saturating_sub(at) < STALE
}
