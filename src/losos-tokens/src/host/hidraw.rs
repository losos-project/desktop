//! The host's security keys: finding them in sysfs and reading their reports.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use crossbeam_channel::Sender;
use tracing::{debug, warn};

use losos_tokens::{free_key, is_fido_descriptor, parse_hid_uevent, RELAYED_PHYS, REPORT_LEN};

use super::route::Event;

/// How often the host looks for keys plugged in or pulled out. A key is
/// touched by hand, so a second is soon enough.
const SCAN_EVERY: Duration = Duration::from_secs(1);

/// Watches /sys/class/hidraw for FIDO keys, opens each one that appears and
/// reads its reports on a thread of its own, and says when one goes.
pub(super) fn watch_keys<'scope>(
    scope: &'scope std::thread::Scope<'scope, '_>,
    events: &Sender<Event>,
) {
    let mut open: BTreeMap<String, u8> = BTreeMap::new();
    loop {
        let present = fido_hidraws();
        for gone in open
            .keys()
            .filter(|dev| !present.contains_key(*dev))
            .cloned()
            .collect::<Vec<_>>()
        {
            let key = open.remove(&gone).unwrap();
            let _ = events.send(Event::KeyGone(key));
        }
        for (dev, info) in present {
            if open.contains_key(&dev) {
                continue;
            }
            let used: BTreeSet<u8> = open.values().copied().collect();
            let Some(key) = free_key(&used) else {
                warn!(%dev, "too many security keys");
                continue;
            };
            let path = Path::new("/dev").join(&dev);
            let device = match OpenOptions::new().read(true).write(true).open(&path) {
                Ok(d) => d,
                Err(e) => {
                    // udev may not have made the node yet; next time.
                    debug!(path = %path.display(), error = %e, "cannot open yet");
                    continue;
                }
            };
            let reader = match device.try_clone() {
                Ok(r) => r,
                Err(e) => {
                    warn!(error = %e, "cannot clone");
                    continue;
                }
            };
            open.insert(dev.clone(), key);
            let _ = events.send(Event::KeyAdded {
                key,
                vendor: info.vendor,
                product: info.product,
                name: info.name,
                device,
            });
            let events = events.clone();
            scope.spawn(move || read_key(key, reader, &events));
        }
        std::thread::sleep(SCAN_EVERY);
    }
}

/// The hidraw devices that are FIDO keys, by name (`hidraw3`), and what
/// their HID parent says about them. The machines' own copies, which a host
/// that is itself a machine would see, are left out.
fn fido_hidraws() -> BTreeMap<String, losos_tokens::HidInfo> {
    let mut found = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/hidraw") else {
        return found;
    };
    for entry in entries.flatten() {
        let device = entry.path().join("device");
        let Ok(descriptor) = std::fs::read(device.join("report_descriptor")) else {
            continue;
        };
        if !is_fido_descriptor(&descriptor) {
            continue;
        }
        let info =
            parse_hid_uevent(&std::fs::read_to_string(device.join("uevent")).unwrap_or_default());
        if info.phys == RELAYED_PHYS {
            continue;
        }
        found.insert(entry.file_name().to_string_lossy().into_owned(), info);
    }
    found
}

/// Reads `key`'s reports until it is pulled out.
fn read_key(key: u8, mut device: File, events: &Sender<Event>) {
    let mut report = [0u8; REPORT_LEN];
    loop {
        match device.read(&mut report) {
            Ok(REPORT_LEN) => {
                if events.send(Event::FromKey(key, report)).is_err() {
                    return;
                }
            }
            Ok(n) => debug!(key, n, "short report"),
            // ENODEV once it is pulled out; watch_keys says so.
            Err(e) => {
                debug!(key, error = %e, "stopped reading");
                return;
            }
        }
    }
}
