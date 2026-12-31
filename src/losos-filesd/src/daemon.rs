//! The daemon: mounts what is plugged in and lets go of what is gone, and
//! powers the machine off once nothing has been here for a while.

mod mounted;
mod way;

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use losos_filesd::{Config, Share, Volume, EJECTED, MEDIA};
use miette::{IntoDiagnostic, Result};
use tracing::info;

use self::mounted::{write_volumes, Mounted};
use crate::devices::candidates;
use crate::init::power_off;
use crate::network_shares::load_shares;
use crate::programs::Programs;
use crate::setup::{link_up, mount_state};
use crate::unlocked::Unlocked;
use crate::{read_config, run};

/// How often the devices are looked at.
const TICK: Duration = Duration::from_secs(1);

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

/// What the daemon knows from one look at the devices to the next.
struct Daemon {
    config: Config,
    /// What is mounted, by its device.
    mounted: BTreeMap<String, Mounted>,
    /// When each device was last tried, whether it mounted or not.
    tried: BTreeMap<String, Instant>,
    /// The volumes that could not be mounted.
    refused: Vec<Volume>,
    programs: Programs,
    /// Since when nothing has been here.
    idle_since: Instant,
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
    let mut daemon = Daemon {
        mounted: BTreeMap::new(),
        tried: BTreeMap::new(),
        refused: Vec::new(),
        programs: Programs::new(&config.run),
        idle_since: Instant::now(),
        config,
    };
    write_volumes(&daemon.mounted, &daemon.refused);
    loop {
        daemon.look();
        std::thread::sleep(TICK);
    }
}

impl Daemon {
    /// One look at the devices, and all that follows from it.
    fn look(&mut self) {
        let mut present = candidates();
        let shares = self
            .config
            .shares
            .as_deref()
            .map_or_else(Default::default, load_shares);
        // A share is "present" as a device of its own name.
        present.extend(shares.iter().map(|s| format!("share:{}", s.name)));

        let released = self.release_gone(&present);
        self.forget_gone(&present);
        let added = self.mount_new(&present, &shares);
        if released || added {
            write_volumes(&self.mounted, &self.refused);
        }

        // The programs the configuration keeps running.
        self.programs.keep_running();
        self.power_off_when_idle(&present);
    }

    /// Unmounts what is gone, and says whether anything was: at once and
    /// lazily, since there is nothing to write back to a device that left. An
    /// ejected one is unmounted already, and goes from the list.
    fn release_gone(&mut self, present: &[String]) -> bool {
        let gone: Vec<String> = self
            .mounted
            .keys()
            .filter(|d| !present.contains(d) || Path::new(EJECTED).join(d).exists())
            .cloned()
            .collect();
        for device in &gone {
            if let Some(m) = self.mounted.remove(device) {
                let path = Path::new(MEDIA).join(&m.name);
                run("umount", &["-l", &path.to_string_lossy()]);
                let _ = std::fs::remove_dir(&path);
                if let Some(unlocked) = Unlocked::of(device) {
                    unlocked.lock();
                }
                info!(device, name = m.name, "gone");
            }
        }
        let refused = self.refused.len();
        self.refused.retain(|v| present.contains(&v.device));
        !gone.is_empty() || refused != self.refused.len()
    }

    /// Lets devices that left be tried again when they come back. One that
    /// would not mount waits to be plugged in again; a share, whose server
    /// may come back, is tried again each minute.
    fn forget_gone(&mut self, present: &[String]) {
        self.tried.retain(|d, at| {
            present.contains(d)
                && !(d.starts_with("share:") && at.elapsed() > Duration::from_mins(1))
        });
        for device in std::fs::read_dir(EJECTED).into_iter().flatten().flatten() {
            let name = device.file_name().to_string_lossy().into_owned();
            if !present.contains(&name) {
                let _ = std::fs::remove_file(device.path());
            }
        }
    }

    /// Mounts each device that has not been tried since it was plugged in,
    /// and says whether the list of them changed.
    fn mount_new(&mut self, present: &[String], shares: &[Share]) -> bool {
        let mut changed = false;
        for device in present {
            if self.mounted.contains_key(device)
                || self.tried.contains_key(device)
                || Path::new(EJECTED).join(device).exists()
            {
                continue;
            }
            self.tried.insert(device.clone(), Instant::now());
            let share = device
                .strip_prefix("share:")
                .and_then(|name| shares.iter().find(|s| s.name == name));
            let mounted = if let Some(share) = share {
                Mounted::share(device, share)
            } else {
                let taken: Vec<String> = self.mounted.values().map(|m| m.name.clone()).collect();
                Mounted::volume(device, &taken).unwrap_or_else(|volume| {
                    self.refused.push(volume);
                    changed = true;
                    None
                })
            };
            if let Some(mounted) = mounted {
                self.mounted.insert(device.clone(), mounted);
                changed = true;
            }
        }
        changed
    }

    /// Nothing here for a while: off, until the host starts the machine again
    /// for the next thing plugged in.
    fn power_off_when_idle(&mut self, present: &[String]) {
        if busy(&self.mounted, present) {
            self.idle_since = Instant::now();
        } else if self
            .config
            .idle
            .is_some_and(|s| self.idle_since.elapsed() >= Duration::from_secs(s))
        {
            info!("nothing plugged in for a while: powering off");
            self.programs.kill();
            power_off();
        }
    }
}
