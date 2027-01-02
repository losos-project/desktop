//! The USB machines, as the router deals with them: what they report, and
//! starting and stopping them.

use std::io::{BufRead, BufReader};
use std::thread;
use std::time::Duration;

use crossbeam_channel::Sender;
use tracing::{info, warn};

use super::{Msg, Router, Source, UsbState};
use crate::guest::{Report, EVENTS};
use crate::machines;
use crate::route::Route;
use crate::usb::{is_busid, Device};
use crate::vsock;

/// Follows a USB machine's reports, reconnecting whenever it restarts.
pub(super) fn listen_to_usb_machine(cid: u32, to: &Sender<Msg>) {
    loop {
        if let Ok(conn) = vsock::connect(cid, EVENTS) {
            info!(cid, "listening to a USB machine");
            if to.send(Msg::UsbUp(cid)).is_err() {
                return;
            }
            for line in BufReader::new(conn).lines() {
                let Ok(line) = line else { break };
                match serde_json::from_str::<Report>(&line) {
                    Ok(report) => {
                        if to.send(Msg::Usb(cid, report)).is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        warn!(error = %e, "the USB machine sent something that is not a report");
                    }
                }
            }
            if to.send(Msg::UsbGone(cid)).is_err() {
                return;
            }
            info!(cid, "a USB machine stopped");
        }
        thread::sleep(Duration::from_secs(1));
    }
}

impl Router {
    /// A device a USB machine reports. What it says is that machine's word,
    /// and a device there may have taken the machine over, so nothing in it is
    /// trusted beyond where the device goes: a busid that is not one is
    /// dropped, and the name is only logged.
    pub(super) fn usb_add(&mut self, cid: u32, device: Device) {
        if !is_busid(&device.busid) {
            warn!(busid = %device.busid, "a USB machine named a device that cannot exist");
            return;
        }
        let route = self.route(&device);
        if route != Route::Hub {
            info!(busid = %device.busid, name = %device.name, cid, ?route, "a device in a USB machine");
            self.place(Source::UsbMachine(cid), device, route);
        }
    }

    pub(super) fn start_usb(&mut self, cid: u32) {
        if let Some(unit) = self.usb.get_mut(&cid).and_then(UsbState::start) {
            Self::start(&unit);
        }
    }

    /// Starts each machine whose controllers the host gave up at boot.
    pub(super) fn start_usb_at_boot(&mut self) {
        let given = self.usb.iter().filter(|(_, usb)| usb.has_taken());
        for cid in given.map(|(cid, _)| *cid).collect::<Vec<_>>() {
            self.start_usb(cid);
        }
    }

    /// Starts the machine a laptop's own radio is in: it was there when the
    /// PC started, so that is the one that stays on, where there is one.
    pub(super) fn start_usb_for_radio(&mut self) {
        let given = || self.usb.iter().filter(|(_, usb)| usb.has_controllers());
        let radio = given()
            .find(|(_, usb)| usb.stays())
            .or_else(|| given().next());
        if let Some(cid) = radio.map(|(cid, _)| *cid) {
            self.start_usb(cid);
        }
    }

    /// A start that failed, such as one that came while the machine was still
    /// being let go, is asked for again, and so is a machine that stays on and
    /// went. Starting a machine that is starting or up does nothing.
    pub(super) fn start_usb_again(&mut self) {
        for unit in self.usb.values_mut().filter_map(UsbState::start_again) {
            Self::start(&unit);
        }
    }

    pub(super) fn usb_up(&mut self, cid: u32) {
        if let Some(usb) = self.usb.get_mut(&cid) {
            usb.came();
        }
    }

    pub(super) fn usb_gone(&mut self, cid: u32) {
        if let Some(usb) = self.usb.get_mut(&cid) {
            usb.went();
        }
        let gone: Vec<String> = self
            .placed
            .keys()
            .filter(|(source, _)| *source == Source::UsbMachine(cid))
            .map(|(_, busid)| busid.clone())
            .collect();
        for busid in gone {
            self.remove(Source::UsbMachine(cid), &busid);
        }
    }

    /// Stops each USB machine that has had nothing plugged into it, but hubs,
    /// for a minute, and does not stay on.
    pub(super) fn stop_idle_usb(&mut self) {
        for (cid, usb) in &mut self.usb {
            let source = Source::UsbMachine(*cid);
            let busy = self.placed.keys().any(|(at, _)| *at == source);
            let Some(unit) = usb.stop_if_idle(busy) else {
                continue;
            };
            info!(unit, "stopping a USB machine: nothing is plugged into it");
            if let Err(e) = machines::unit("stop", &unit) {
                warn!(error = %e, "cannot stop a USB machine");
            }
        }
    }
}
