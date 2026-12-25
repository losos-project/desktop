//! Getting a device to where it goes, trying again while its machine is
//! not up, and clearing up after it is pulled out.

use std::thread;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::relay::{export, relay};
use super::{Msg, Placed, Router, Source};
use crate::machines;
use crate::route::Route;
use crate::usb::Device;
use crate::usbip;

impl Router {
    pub(super) fn place(&mut self, source: Source, device: Device, route: Route) {
        let busid = device.busid.clone();
        let mut placed = Placed {
            device,
            route,
            machine: None,
            disposable: None,
            pending: false,
            parked: false,
            attached: false,
            relaying: false,
        };
        if route == Route::Bluetooth {
            let mut bt = self.bluetooth.lock().expect("not poisoned");
            bt.radio = Some(placed.device.name.clone());
            if !bt.on {
                info!(busid = %busid, name = %placed.device.name, "a Bluetooth radio, waiting for Bluetooth to be turned on");
                placed.parked = true;
                drop(bt);
                self.placed.insert((source, busid), placed);
                return;
            }
        }
        if route == Route::Host {
            // From the USB machine to the host's own virtual controller.
            let usb = self.config.usb.as_ref().map(|m| m.machine.cid);
            let device = placed.device.clone();
            let events = self.events.clone();
            thread::spawn(move || {
                let Some(usb) = usb else { return };
                match export(usb, &device.busid)
                    .and_then(|(conn, devid, speed)| usbip::attach(&conn, devid, speed))
                {
                    Ok(port) => {
                        info!(busid = %device.busid, name = %device.name, port, "plugged into the host");
                        let _ = events.send(Msg::Relayed(device.busid.clone()));
                    }
                    Err(e) => {
                        warn!(busid = %device.busid, error = %e, "cannot plug a device into the host")
                    }
                }
            });
            self.placed.insert((source, busid), placed);
            return;
        }
        match self.machine_for(route) {
            Ok((machine, cid, disposable)) => {
                placed.machine = Some(machine.clone());
                placed.disposable = disposable;
                if self.deliver(source, &placed.device, &machine, cid) {
                    placed.attached = source == Source::Host;
                    placed.relaying = source == Source::UsbMachine;
                } else {
                    placed.pending = true;
                }
            }
            Err(e) => {
                warn!(busid = %busid, error = %e, "no machine for a device; it stays unconfigured");
            }
        }
        self.placed.insert((source, busid), placed);
    }

    /// Gets a device to its machine; false when the machine is not up to
    /// take it yet.
    fn deliver(&self, source: Source, device: &Device, machine: &str, cid: u32) -> bool {
        match source {
            Source::Host => match machines::attach(machine, device) {
                Ok(()) => {
                    info!(busid = %device.busid, name = %device.name, machine, "passed through");
                    true
                }
                Err(e) => {
                    info!(busid = %device.busid, machine, error = %e, "cannot pass a device through yet");
                    false
                }
            },
            Source::UsbMachine => {
                let Some(usb) = self.config.usb.as_ref().map(|m| m.machine.cid) else {
                    return true;
                };
                let device = device.clone();
                let machine = machine.to_owned();
                let events = self.events.clone();
                thread::spawn(move || relay(usb, cid, &device, &machine, &events));
                true
            }
        }
    }

    pub(super) fn retry(&mut self) {
        // A start that failed, such as one that came while libvirt was
        // still letting the machine go, is asked for again. Starting a
        // machine that is starting or up does nothing.
        if let (Some(since), Some(usb)) = (self.usb_starting, &self.config.usb) {
            if since.elapsed() >= Duration::from_secs(30) {
                let unit = usb.machine.unit.clone();
                self.usb_starting = Some(Instant::now());
                self.start(&unit);
            }
        }
        let pending: Vec<(Source, String)> = self
            .placed
            .iter()
            .filter(|(_, p)| p.pending && !p.relaying)
            .map(|(k, _)| k.clone())
            .collect();
        for key in pending {
            let p = &self.placed[&key];
            let (Some(machine), device) = (p.machine.clone(), p.device.clone()) else {
                continue;
            };
            // A machine that stopped since, such as the files machine gone
            // idle, starts again for it.
            if let Some(unit) = self.unit_of(&machine) {
                self.start(&unit);
            }
            let cid = self.cid_of(&machine).unwrap_or(0);
            if self.deliver(key.0, &device, &machine, cid) {
                if let Some(p) = self.placed.get_mut(&key) {
                    p.pending = false;
                    p.attached = key.0 == Source::Host;
                    p.relaying = key.0 == Source::UsbMachine;
                }
            }
        }
    }

    pub(super) fn remove(&mut self, source: Source, busid: &str) {
        let Some(placed) = self.placed.remove(&(source, busid.to_owned())) else {
            return;
        };
        if placed.route == Route::Bluetooth {
            self.bluetooth.lock().expect("not poisoned").radio = None;
        }
        if let Some(cid) = placed.disposable {
            if let Some(machine) = &placed.machine {
                info!(busid, machine = %machine, "unplugged; destroying its disposable machine");
                if let Err(e) = machines::destroy(machine) {
                    warn!(machine = %machine, error = %e, "cannot destroy a disposable machine");
                }
            }
            self.bridges.remove(&cid);
            self.free_cids.insert(cid);
        } else if let (Source::Host, Some(machine)) = (source, &placed.machine) {
            let _ = machines::detach(machine, &placed.device);
            info!(busid, machine = %machine, "unplugged");
        } else {
            info!(busid, "unplugged");
        }
    }
}
