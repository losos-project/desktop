//! Telling the hub, and so the hosts, what changed on the screen.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use app_server_core::{Hub, Locked, Tracked};
use app_windows_protocol::{Message, WindowInfo, WindowRef};

/// The hub's windows, kept up to date.
pub struct Changes;

impl Changes {
    /// Brings the hub's windows up to `current` and broadcasts the differences.
    pub fn apply(hub: &Hub, current: &BTreeMap<u32, (WindowInfo, u32)>) {
        let mut events = Vec::new();
        {
            let mut windows = hub.windows.locked();
            windows.retain(|id, _| {
                let keep = current.contains_key(id);
                if !keep {
                    events.push(Message::WindowClosed(WindowRef { window: *id }));
                }
                keep
            });
            for (id, (info, pid)) in current {
                match windows.get_mut(id) {
                    Some(known) if known.info == *info => {}
                    Some(known) => {
                        known.info = info.clone();
                        events.push(Message::WindowChanged(info.clone()));
                    }
                    None => {
                        windows.insert(
                            *id,
                            Tracked {
                                info: info.clone(),
                                pid: pid.cast_signed(),
                                keyframe: Arc::new(AtomicBool::new(true)),
                            },
                        );
                        events.push(Message::WindowOpened(info.clone()));
                    }
                }
            }
        }
        for event in &events {
            hub.broadcast(event);
        }
    }
}
