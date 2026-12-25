//! What the daemon sets up before it looks at anything plugged in: the
//! state disk and the network card.

use std::path::Path;
use std::time::Duration;

use miette::{bail, miette, IntoDiagnostic, Result};
use tracing::info;

use crate::run;

/// Mounts the state disk, giving it a filesystem the first time, as
/// losos-netd does.
pub fn mount_state(device: &Path, path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).into_diagnostic()?;
    let (device, path) = (device.to_string_lossy(), path.to_string_lossy());
    for _ in 0..50 {
        if Path::new(&*device).exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let options = "noatime,nodev,nosuid,noexec";
    if run("mount", &["-o", options, &device, &path]) {
        return Ok(());
    }
    info!(device = %device, "making the state disk's filesystem");
    if !run("mke2fs", &["-L", "losos-state", &device])
        || !run("mount", &["-o", options, &device, &path])
    {
        bail!("cannot mount the state disk {device} on {path}");
    }
    Ok(())
}

/// Brings up the one network card, by its MAC, with its address and
/// router, and names the DNS server.
pub fn link_up(mac: &str, address: &str, router: &str, nameserver: Option<&str>) -> Result<()> {
    let mut name = None;
    for _ in 0..100 {
        name = std::fs::read_dir("/sys/class/net")
            .into_iter()
            .flatten()
            .flatten()
            .find(|e| {
                std::fs::read_to_string(e.path().join("address"))
                    .is_ok_and(|a| a.trim().eq_ignore_ascii_case(mac))
            })
            .map(|e| e.file_name().to_string_lossy().into_owned());
        if name.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let name = name.ok_or_else(|| miette!("no network card {mac}"))?;
    run("ip", &["link", "set", "dev", "lo", "up"]);
    run("ip", &["link", "set", "dev", &name, "up"]);
    run("ip", &["addr", "replace", address, "dev", &name]);
    run(
        "ip",
        &["route", "replace", "default", "via", router, "dev", &name],
    );
    if let Some(server) = nameserver {
        std::fs::write("/etc/resolv.conf", format!("nameserver {server}\n")).into_diagnostic()?;
    }
    Ok(())
}
