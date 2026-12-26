//! The USB machine, as the router sees it: the controllers it is given, its
//! reports, and starting and stopping it.

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use tracing::{info, warn};

use super::{Msg, Router, Source, IDLE};
use crate::guest::{Report, EVENTS};
use crate::machines;
use crate::route::Route;
use crate::usb::{is_busid, Device};
use crate::vsock;

/// The PCI functions in the passthrough unit's hostdev definitions:
/// `<address domain='0x0000' bus='0x00' slot='0x14' function='0x0'/>`.
pub(super) fn controllers(dir: &Path) -> BTreeSet<String> {
    let hex = |s: &str, key: &str| -> Option<u32> {
        let at = s.find(&format!("{key}='0x"))? + key.len() + 4;
        let end = s[at..].find('\'')? + at;
        u32::from_str_radix(&s[at..end], 16).ok()
    };
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path()).ok())
        .flat_map(|xml| {
            xml.split("<address ")
                .skip(1)
                .filter_map(|a| {
                    Some(format!(
                        "{:04x}:{:02x}:{:02x}.{:x}",
                        hex(a, "domain")?,
                        hex(a, "bus")?,
                        hex(a, "slot")?,
                        hex(a, "function")?
                    ))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(super) fn bound_to_vfio(function: &str) -> bool {
    fs::read_link(format!("/sys/bus/pci/devices/{function}/driver"))
        .is_ok_and(|d| d.ends_with("vfio-pci"))
}

/// Follows the USB machine's reports, reconnecting whenever it restarts.
pub(super) fn listen_to_usb_machine(cid: u32, to: &Sender<Msg>) {
    loop {
        if let Ok(conn) = vsock::connect(cid, EVENTS) {
            info!("listening to the USB machine");
            if to.send(Msg::UsbUp).is_err() {
                return;
            }
            for line in BufReader::new(conn).lines() {
                let Ok(line) = line else { break };
                match serde_json::from_str::<Report>(&line) {
                    Ok(report) => {
                        if to.send(Msg::Usb(report)).is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        warn!(error = %e, "the USB machine sent something that is not a report");
                    }
                }
            }
            if to.send(Msg::UsbGone).is_err() {
                return;
            }
            info!("the USB machine stopped");
        }
        thread::sleep(Duration::from_secs(1));
    }
}

impl Router {
    /// A device the USB machine reports. What it says is the USB machine's
    /// word, and a device there may have taken the machine over, so nothing
    /// in it is trusted beyond where the device goes: a busid that is not
    /// one is dropped, and the name is only logged.
    pub(super) fn usb_add(&mut self, device: Device) {
        if !is_busid(&device.busid) {
            warn!(busid = %device.busid, "the USB machine named a device that cannot exist");
            return;
        }
        let route = self.route(&device);
        if route != Route::Hub {
            info!(busid = %device.busid, name = %device.name, ?route, "a device in the USB machine");
            self.usb_idle = None;
            self.place(Source::UsbMachine, device, route);
        }
    }

    pub(super) fn start_usb(&mut self) {
        if self.usb_up || self.usb_starting.is_some() {
            return;
        }
        if let Some(usb) = &self.config.usb {
            self.usb_starting = Some(Instant::now());
            Self::start(&usb.machine.unit);
        }
    }

    pub(super) fn usb_up(&mut self) {
        self.usb_up = true;
        self.usb_starting = None;
        self.usb_idle = Some(Instant::now());
    }

    pub(super) fn usb_gone(&mut self) {
        self.usb_up = false;
        self.usb_starting = None;
        self.usb_idle = None;
        let gone: Vec<String> = self
            .placed
            .keys()
            .filter(|(s, _)| *s == Source::UsbMachine)
            .map(|(_, b)| b.clone())
            .collect();
        for busid in gone {
            self.remove(Source::UsbMachine, &busid);
        }
    }

    /// Stops the USB machine once it has had nothing plugged into it, but
    /// hubs, for a minute.
    pub(super) fn stop_usb_if_idle(&mut self) {
        if !self.usb_up {
            return;
        }
        let busy = self.placed.keys().any(|(s, _)| *s == Source::UsbMachine);
        if busy {
            self.usb_idle = None;
            return;
        }
        let since = *self.usb_idle.get_or_insert_with(Instant::now);
        if since.elapsed() >= IDLE {
            if let Some(usb) = &self.config.usb {
                info!("stopping the USB machine: nothing is plugged into it");
                if let Err(e) = machines::unit("stop", &usb.machine.unit) {
                    warn!(error = %e, "cannot stop the USB machine");
                }
            }
            self.usb_idle = None;
        }
    }
}
