//! The thread that decides where every report goes.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;

use crossbeam_channel::{Receiver, Sender, TrySendError};
use tracing::{info, warn};

use losos_tokens::{Frame, Router, REPORT_LEN};

/// What the router thread hears about.
pub(super) enum Event {
    KeyAdded {
        key: u8,
        vendor: u32,
        product: u32,
        name: String,
        device: File,
    },
    KeyGone(u8),
    FromKey(u8, [u8; REPORT_LEN]),
    MachineJoined(u64, String, Sender<Frame>),
    MachineGone(u64),
    FromMachine(u64, u8, [u8; REPORT_LEN]),
}

/// Decides where every report goes and tells machines about keys. The only
/// thread that writes to a key or to a machine's queue.
pub(super) fn route(heard: Receiver<Event>) {
    struct Key {
        vendor: u32,
        product: u32,
        name: String,
        device: File,
    }
    let mut keys: BTreeMap<u8, Key> = BTreeMap::new();
    let mut machines: BTreeMap<u64, (String, Sender<Frame>)> = BTreeMap::new();
    let mut router = Router::<u64>::new();
    let send = |machines: &BTreeMap<u64, (String, Sender<Frame>)>, id: u64, frame: Frame| {
        if let Some((name, queue)) = machines.get(&id) {
            if let Err(TrySendError::Full(_)) = queue.try_send(frame) {
                warn!(machine = %name, "dropped a report: the machine is not reading");
            }
        }
    };
    let add = |key: u8, k: &Key| Frame::Add {
        key,
        vendor: k.vendor,
        product: k.product,
        name: k.name.clone(),
    };
    for event in heard {
        match event {
            Event::KeyAdded {
                key,
                vendor,
                product,
                name,
                device,
            } => {
                info!(key, %name, "security key plugged in");
                let k = Key {
                    vendor,
                    product,
                    name,
                    device,
                };
                for &id in machines.keys() {
                    send(&machines, id, add(key, &k));
                }
                keys.insert(key, k);
            }
            Event::KeyGone(key) => {
                if let Some(k) = keys.remove(&key) {
                    info!(key, name = %k.name, "security key pulled out");
                }
                router.key_gone(key);
                for &id in machines.keys() {
                    send(&machines, id, Frame::Remove { key });
                }
            }
            Event::FromKey(key, report) => {
                if let Some(id) = router.from_key(key, &report) {
                    send(&machines, id, Frame::Report { key, report });
                }
            }
            Event::MachineJoined(id, name, queue) => {
                info!(machine = %name, "machine connected for security keys");
                machines.insert(id, (name, queue));
                for (&key, k) in &keys {
                    send(&machines, id, add(key, k));
                }
            }
            Event::MachineGone(id) => {
                if let Some((name, _)) = machines.remove(&id) {
                    info!(machine = %name, "machine hung up");
                }
                router.machine_gone(&id);
            }
            Event::FromMachine(id, key, report) => {
                let Some(k) = keys.get_mut(&key) else {
                    continue;
                };
                if !router.from_machine(&id, key, &report) {
                    if let Some((name, _)) = machines.get(&id) {
                        warn!(machine = %name, key, "refused a report on a channel that is not its own");
                    }
                    continue;
                }
                if let Some((name, _)) = machines.get(&id) {
                    if losos_tokens::ctaphid::init_nonce(&report).is_some() {
                        info!(machine = %name, key = %k.name, "machine is using the security key");
                    }
                }
                // hidraw takes the report number first, 0 on a FIDO key.
                let mut out = [0u8; REPORT_LEN + 1];
                out[1..].copy_from_slice(&report);
                if let Err(e) = k.device.write_all(&out) {
                    warn!(key, error = %e, "cannot write to the security key");
                }
            }
        }
    }
}
