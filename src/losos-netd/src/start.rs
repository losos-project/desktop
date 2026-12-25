//! Everything the daemon sets up before its threads run: the state disk,
//! the kernel's settings and the firewall.

use std::path::Path;
use std::time::Duration;

use losos_netd::Config;
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use tracing::{info, warn};

use crate::{daemon, edge_run, mdns};

pub fn run_daemon(config_path: &str) -> Result<()> {
    let text = std::fs::read_to_string(config_path)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot read {config_path}"))?;
    let config = Config::parse(&text).map_err(|e| miette!("{config_path}: {e}"))?;

    daemon::prepare().into_diagnostic()?;
    if let Some((device, path)) = &config.state_disk {
        mount_state(device, path)?;
    }
    // Routing is this machine's job; nothing the host or a card sends
    // should turn it off, and nothing else touches these.
    for (key, value) in [
        ("net/ipv4/ip_forward", "1"),
        ("net/ipv4/conf/all/rp_filter", "1"),
        ("net/ipv4/conf/default/rp_filter", "1"),
        // IPv4 only through the machine (docs/not-done.md): no card takes
        // an IPv6 address a network hands out, so nothing leaves by IPv6
        // around the firewall.
        ("net/ipv6/conf/all/disable_ipv6", "1"),
        ("net/ipv6/conf/default/disable_ipv6", "1"),
    ] {
        if let Err(e) = std::fs::write(Path::new("/proc/sys").join(key), value) {
            warn!(key, error = %e, "cannot set");
        }
    }
    daemon::run_quiet("ip", &["link", "set", "dev", "lo", "up"]);
    if let Some(rules) = &config.nft_base {
        if !daemon::run_quiet("nft", &["-f", &rules.to_string_lossy()]) {
            bail!("cannot load the firewall from {}", rules.display());
        }
    }
    daemon::import(&config);

    let shared = daemon::shared(config);
    {
        let shared = shared.clone();
        std::thread::spawn(move || {
            if let Err(e) = daemon::serve(shared) {
                warn!(error = %e, "the control socket");
                std::process::exit(1);
            }
        });
    }
    {
        let shared = shared.clone();
        std::thread::spawn(move || daemon::power_button(shared));
    }
    {
        let shared = shared.clone();
        std::thread::spawn(move || mdns::reflect(shared));
    }
    {
        let shared = shared.clone();
        let edge = shared.edge.clone();
        std::thread::spawn(move || edge_run::run(shared, edge));
    }
    daemon::run_loop(shared);
    Ok(())
}

/// Mounts the state disk, giving it a filesystem the first time: the host
/// makes it as an empty file when the machine first starts, and nothing
/// lays it out before then.
fn mount_state(device: &Path, path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).into_diagnostic()?;
    let (device, path) = (device.to_string_lossy(), path.to_string_lossy());
    for attempt in 0..30 {
        if Path::new(&*device).exists() {
            break;
        }
        if attempt == 29 {
            bail!("no state disk at {device}");
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if daemon::run_quiet(
        "mount",
        &["-o", "noatime,nodev,nosuid,noexec", &device, &path],
    ) {
        return Ok(());
    }
    info!(device = %device, "making the state disk's filesystem");
    if !daemon::run_quiet("mke2fs", &["-L", "losos-network", &device])
        || !daemon::run_quiet(
            "mount",
            &["-o", "noatime,nodev,nosuid,noexec", &device, &path],
        )
    {
        bail!("cannot mount the state disk {device} on {path}");
    }
    Ok(())
}
