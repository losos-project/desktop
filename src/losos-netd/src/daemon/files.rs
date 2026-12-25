//! The daemon's files: where the networks are saved, what it needs before its
//! first look, and the networks the host had saved.

use std::io;
use std::path::{Path, PathBuf};

use losos_netd::saved::{self, Saved};
use losos_netd::{wpa, Config};
use tracing::{info, warn};

use super::dhcp::DHCP_DIR;

pub(super) fn read(path: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_owned())
}

pub(super) fn state_dir(config: &Config) -> PathBuf {
    config
        .state_disk
        .as_ref()
        .map(|(_, path)| path.join("connections"))
        .unwrap_or_else(|| PathBuf::from("/run/losos-netd/connections"))
}

/// The files and setup the daemon needs before its first look.
pub fn prepare() -> io::Result<()> {
    for dir in [
        "/run/losos-netd",
        DHCP_DIR,
        wpa::CONTROL_DIR,
        "/run/losos-adblock",
    ] {
        std::fs::create_dir_all(dir)?;
    }
    let exe = std::env::current_exe()?;
    let hook = "/run/losos-netd/dhcp-hook";
    std::fs::write(
        hook,
        format!("#!/bin/sh\nexec {} dhcp \"$@\"\n", exe.display()),
    )?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(hook, std::fs::Permissions::from_mode(0o755))?;
    std::fs::write(
        "/run/losos-netd/wpa_supplicant.conf",
        format!("ctrl_interface={}\nupdate_config=0\n", wpa::CONTROL_DIR),
    )?;
    Ok(())
}

/// Takes in the networks the host had saved, once.
pub fn import(config: &Config) {
    let Some(host) = &config.host else { return };
    let dir = state_dir(config);
    let marker = dir.join(".imported");
    if marker.exists() {
        return;
    }
    let known = saved::load(&dir);
    for entry in std::fs::read_dir(host.join("import"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        if let Some(network) = Saved::from_keyfile(&text) {
            if known
                .iter()
                .any(|k| k.uuid == network.uuid || k.ssid == network.ssid)
            {
                continue;
            }
            match saved::store(&dir, &network) {
                Ok(()) => info!(name = network.name, "took in a network the host had saved"),
                Err(e) => warn!(error = %e, "cannot save"),
            }
        }
    }
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(marker, "");
}
