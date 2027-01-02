//! The host's own ports: what the kernel says is plugged into them, and
//! holding them so that nothing there is configured before the router says.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::{Delivery, Placed, Router, Source, UsbState};
use crate::ports::Ports;
use crate::route::Route;
use crate::uevent;
use crate::usb::{is_busid, Device};

impl Router {
    pub(super) fn kernel(&mut self, ev: &uevent::Event) {
        let dir = Path::new("/sys").join(ev.get("DEVPATH").trim_start_matches('/'));
        match (ev.get("ACTION"), ev.usb_device()) {
            ("add", Some(_)) => self.host_add(&dir),
            ("remove", Some(name)) => self.remove(Source::Host, name),
            _ => {}
        }
    }

    /// Everything on the host's own ports, hubs before what is behind them.
    /// A machine with no USB at all has no such directory, and still has
    /// Bluetooth's page to answer.
    pub(super) fn present() -> Vec<PathBuf> {
        let mut present: Vec<PathBuf> = fs::read_dir("/sys/bus/usb/devices")
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        present.sort_by_key(|p| {
            let name = p
                .file_name()
                .map_or_default(|n| n.to_string_lossy().into_owned());
            (!name.starts_with("usb"), name.matches('.').count(), name)
        });
        present
    }

    /// Catches up after lost events: what went is removed, every port is held
    /// again, and what came, or the host keeps, is looked at as when the
    /// router starts. A device in a machine stays there.
    pub(super) fn look_again(&mut self) {
        warn!("missed device events, so looking at every device again");
        let present = Self::present();
        let there = |name: &str, device: &Device| {
            present
                .iter()
                .any(|dir| dir.ends_with(name) && device.is_still_at(dir))
        };
        let gone: Vec<String> = self
            .placed
            .iter()
            .filter(|((source, name), p)| *source == Source::Host && !there(name, &p.device))
            .map(|((_, name), _)| name.clone())
            .collect();
        for name in gone {
            self.remove(Source::Host, &name);
        }
        for dir in present {
            let moved = self.placed.iter().any(|((source, name), p)| {
                *source == Source::Host && p.route != Route::Host && dir.ends_with(name)
            });
            if !moved {
                self.host_add(&dir);
            }
        }
    }

    /// A device on the host's own ports, new or there since before the
    /// router started.
    pub(super) fn host_add(&mut self, dir: &Path) {
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return;
        };
        if name.starts_with("usb") {
            self.ports.claim(dir, &name);
            if let Err(e) = Ports::ask_first(&dir.join("authorized_default")) {
                warn!(hub = %name, error = %e, "the kernel uses new devices unasked");
            }
            return;
        }
        if !is_busid(&name) {
            return;
        }
        let device = match Device::read(dir) {
            Ok(d) => d,
            Err(e) => {
                warn!(busid = %name, error = %e, "cannot read a device");
                return;
            }
        };
        let canonical = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let route = if self.disks.iter().any(|d| d.starts_with(&canonical)) {
            // It holds a mounted disk, which the host booted from.
            Route::Host
        } else {
            self.route(&device)
        };
        let usb_machine = device.controller.as_ref().and_then(|controller| {
            let holds = |(_, usb): &(&u32, &UsbState)| usb.holds(controller);
            self.usb.iter().find(holds).map(|(cid, _)| *cid)
        });
        if let Err(e) = device.allow(dir) {
            warn!(busid = %name, error = %e, "cannot allow a device");
            return;
        }
        if matches!(route, Route::Hub | Route::Host) {
            self.ports.give_back(&name);
        }
        if route == Route::Hub {
            if let Err(e) = device.configure(dir) {
                warn!(busid = %name, error = %e, "cannot configure a hub");
                self.ports.hold(&name);
                return;
            }
            // Its ports, once its driver has it.
            let deadline = Instant::now() + Duration::from_secs(2);
            while !dir.join("maxchild").exists() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(20));
            }
            self.ports.claim(dir, &name);
            return;
        }
        if let (Some(cid), true) = (usb_machine, route != Route::Host) {
            // Its controller is the USB machine's, which takes it, and the
            // device with it, as it starts.
            info!(busid = %name, name = %device.name, "waking the USB machine for a device");
            self.start_usb(cid);
            self.placed.insert(
                (Source::Host, name),
                Placed {
                    parked: true,
                    ..Placed::new(device, route)
                },
            );
            return;
        }
        if route == Route::Host {
            if let Err(e) = device.configure(dir) {
                warn!(busid = %name, error = %e, "cannot configure a device for the host");
                self.ports.hold(&name);
            }
            info!(busid = %name, name = %device.name, "kept on the host");
            self.placed.insert(
                (Source::Host, name),
                Placed {
                    delivery: Delivery::Direct,
                    ..Placed::new(device, route)
                },
            );
            return;
        }
        self.ports.hold(&name);
        self.place(Source::Host, device, route);
    }
}
