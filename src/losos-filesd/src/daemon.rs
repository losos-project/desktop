//! The daemon: mounts what is plugged in and lets go of what is gone, and
//! powers the machine off once nothing has been here for a while.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use losos_filesd::{mount_name, mount_options, volume_line, Volume, EJECTED, MEDIA, VOLUMES};
use miette::{IntoDiagnostic, Result};
use tracing::{info, warn};

use crate::devices::{candidates, probe, size_of};
use crate::init::power_off;
use crate::network_shares::{load_shares, mount_share};
use crate::programs::Programs;
use crate::setup::{link_up, mount_state};
use crate::{read_config, run};

/// How often the devices are looked at.
const TICK: Duration = Duration::from_secs(1);

struct Mounted {
    name: String,
    volume: Volume,
}

fn write_volumes(mounted: &BTreeMap<String, Mounted>) {
    let text: String = mounted
        .values()
        .map(|m| volume_line(&m.name, &m.volume, size_of(&m.volume.device)))
        .collect();
    let partial = format!("{VOLUMES}.new");
    if let Err(e) = std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, VOLUMES))
    {
        warn!(error = %e, "cannot write the volume list");
    }
}

/// Is something here that a person may still want: a volume, a device
/// that could become one, or a card reader that could be given a card?
fn busy(mounted: &BTreeMap<String, Mounted>, candidates: &[String]) -> bool {
    !mounted.is_empty()
        || !candidates.is_empty()
        || std::fs::read_dir("/sys/class/mmc_host")
            .into_iter()
            .flatten()
            .flatten()
            .next()
            .is_some()
}

pub fn daemon(config_path: &str) -> Result<()> {
    let config = read_config(config_path)?;
    for dir in [MEDIA, EJECTED, "/run/losos-filesd"] {
        std::fs::create_dir_all(dir).into_diagnostic()?;
    }
    if let Some((device, path)) = &config.state_disk {
        mount_state(device, path)?;
    }
    if let Some((mac, address, router)) = &config.link {
        link_up(mac, address, router, config.nameserver.as_deref())?;
    }
    let mut mounted: BTreeMap<String, Mounted> = BTreeMap::new();
    let mut tried: BTreeMap<String, Instant> = BTreeMap::new();
    let mut programs = Programs::new(&config.run);
    let mut idle_since = Instant::now();
    write_volumes(&mounted);
    loop {
        let mut present = candidates();
        let shares = config
            .shares
            .as_deref()
            .map(load_shares)
            .unwrap_or_default();
        // A share is "present" as a device of its own name.
        present.extend(shares.iter().map(|s| format!("share:{}", s.name)));

        // Gone: unmounted at once, lazily, since there is nothing to
        // write back to a device that left. An ejected one is unmounted
        // already, and goes from the list.
        let gone: Vec<String> = mounted
            .keys()
            .filter(|d| !present.contains(d) || Path::new(EJECTED).join(d).exists())
            .cloned()
            .collect();
        let mut changed = false;
        for device in gone {
            if let Some(m) = mounted.remove(&device) {
                let path = Path::new(MEDIA).join(&m.name);
                run("umount", &["-l", &path.to_string_lossy()]);
                let _ = std::fs::remove_dir(&path);
                info!(device, name = m.name, "gone");
                changed = true;
            }
        }
        // A device that would not mount waits to be plugged in again; a
        // share, whose server may come back, is tried again each minute.
        tried.retain(|d, at| {
            present.contains(d)
                && !(d.starts_with("share:") && at.elapsed() > Duration::from_secs(60))
        });
        for device in std::fs::read_dir(EJECTED).into_iter().flatten().flatten() {
            let name = device.file_name().to_string_lossy().into_owned();
            if !present.contains(&name) {
                let _ = std::fs::remove_file(device.path());
            }
        }

        // New: mounted under its name, once; one that will not mount is
        // tried again only after it has been plugged in again.
        for device in &present {
            if mounted.contains_key(device)
                || tried.contains_key(device)
                || Path::new(EJECTED).join(device).exists()
            {
                continue;
            }
            tried.insert(device.clone(), Instant::now());
            if let Some(share) = device
                .strip_prefix("share:")
                .and_then(|n| shares.iter().find(|s| s.name == n))
            {
                if mount_share(share) {
                    let volume = Volume {
                        device: device.clone(),
                        label: share.name.clone(),
                        uuid: String::new(),
                        fstype: share.fstype.clone(),
                    };
                    let name = share.name.clone();
                    info!(name, source = share.source, "share mounted");
                    mounted.insert(device.clone(), Mounted { name, volume });
                    changed = true;
                }
                continue;
            }
            let Some(volume) = probe(device) else {
                continue;
            };
            let Some((fstype, options)) = mount_options(&volume.fstype) else {
                info!(device, fstype = volume.fstype, "not files; left alone");
                continue;
            };
            let taken: Vec<String> = mounted.values().map(|m| m.name.clone()).collect();
            let name = mount_name(&volume, &taken);
            let path = Path::new(MEDIA).join(&name);
            let _ = std::fs::create_dir_all(&path);
            let dev = format!("/dev/{device}");
            if run(
                "mount",
                &["-t", fstype, "-o", options, &dev, &path.to_string_lossy()],
            ) {
                info!(device, name, fstype, "mounted");
                mounted.insert(device.clone(), Mounted { name, volume });
                changed = true;
            } else {
                warn!(device, fstype, "cannot mount");
                let _ = std::fs::remove_dir(&path);
            }
        }
        if changed {
            write_volumes(&mounted);
        }

        // The programs the configuration keeps running.
        programs.keep_running();

        // Nothing here for a while: off, until the host starts the machine
        // again for the next thing plugged in.
        if busy(&mounted, &present) {
            idle_since = Instant::now();
        } else if config
            .idle
            .is_some_and(|s| idle_since.elapsed() >= Duration::from_secs(s))
        {
            info!("nothing plugged in for a while: powering off");
            programs.kill();
            power_off();
        }
        std::thread::sleep(TICK);
    }
}
