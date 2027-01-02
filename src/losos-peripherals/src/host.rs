//! The router: where each USB device goes, and getting it there.
//!
//! Devices come from two places. A USB machine holds the USB controllers
//! it is given and reports what is plugged into them (guest.rs); a device
//! there reaches its machine as a USB/IP stream the router relays between
//! two vsock connections, one to the USB machine and one to the machine it
//! goes to, or plugs into the host's own virtual controller when it is the
//! host's. The host's own controllers (keep.rs) have their ports claimed
//! (ports.rs), so a device there waits, unconfigured, until the router
//! configures it for the host or hands it to its machine's QEMU.
//!
//! Machines are lazy: none runs until a device needs it. The USB machine's
//! controllers are the host's while it is stopped, ports claimed like the
//! rest, and the first device plugged into one starts it; its unit takes the
//! controllers from the host as it starts, and gives them back when the
//! router stops it again, a minute after its last device went. Controllers
//! that had a device other than a drive when the PC started are a second USB
//! machine's, which has them from then on and never stops. The
//! Bluetooth machine runs while Bluetooth is on, which Settings' Bluetooth
//! page turns on and off through `losos-peripherals bluetoothctl`; while it
//! is off the radio waits where it is. A disposable machine is made for a
//! device when it comes and destroyed when it goes.
//!
//! Most disposable machines are BusyBox and the device's driver. A sound
//! card needs more than a driver to be any use, so its machine is NixOS,
//! with Kicksecure's hardening and a sound server (nixos/guest/sound.nix),
//! and the router makes a socket on the host for it (a bridge): the host's
//! own sound server reaches the machine's through it, and plays to the
//! card from there. A printer's machine is the same with CUPS
//! (nixos/guest/printer.nix), which the host's CUPS sends jobs to, and a
//! camera's with ffmpeg (nixos/guest/camera.nix), which the host's
//! cameras stream from (camera.rs).
//!
//! What goes where is route.rs's. /run/losos-peripherals/devices.json says
//! where every device is, for Settings.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;
use tracing::warn;

use crate::bridge::Bridged;
use crate::drivers::Drivers;
use crate::guest::Report;
use crate::ports::Ports;
use crate::uevent;
use bluetooth::Bluetooth;

mod bluetooth;
mod bluetoothctl;
mod config;
mod machine;
mod own_ports;
mod place;
mod placed;
mod relay;
mod serve;
mod usb_machine;
mod usb_state;

pub use bluetoothctl::bluetoothctl_client;
pub use config::{Config, Disposable, Machine, UsbMachine};
use placed::{Delivery, Placed};
pub(crate) use relay::connect_when_up;
pub use serve::serve;
use usb_state::UsbState;

/// Where a device is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Source {
    /// On one of the host's own ports.
    Host,
    /// On a controller the USB machine at this vsock address holds.
    UsbMachine(u32),
}

impl Source {
    /// What devices.json calls it.
    fn name(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::UsbMachine(_) => "usb-machine",
        }
    }
}

enum Msg {
    Kernel(uevent::Event),
    /// Some of the kernel's events were lost.
    KernelLost,
    /// What the USB machine at this vsock address says, and that it came and
    /// went.
    Usb(u32, Report),
    UsbUp(u32),
    UsbGone(u32),
    SetBluetooth(bool),
    /// A device from a USB machine is in its machine now.
    Relayed(Source, String),
    /// A device's relay ended: pulled out, or its machine went away or
    /// never listened, so it is tried again while it is still plugged in.
    RelayEnded(Source, String),
}

struct Router {
    config: Config,
    /// For the threads the router starts, to say how they went.
    events: Sender<Msg>,
    ports: Ports,
    disks: Vec<PathBuf>,
    placed: HashMap<(Source, String), Placed>,
    free_cids: BTreeSet<u32>,
    drivers: Drivers,
    /// The USB machines, by their vsock addresses.
    usb: BTreeMap<u32, UsbState>,
    bluetooth: Arc<Mutex<Bluetooth>>,
    /// Each disposable machine's bridges, by its vsock address; dropping
    /// them closes their sockets.
    bridges: HashMap<u32, Vec<Bridged>>,
}

const STATE: &str = "/run/losos-peripherals/devices.json";
const DISPOSABLE: &str = "disposable-";

impl Router {
    fn save(&self) {
        let devices: Vec<serde_json::Value> = self
            .placed
            .iter()
            .map(|((source, _), p)| {
                serde_json::json!({
                    "source": source.name(),
                    "busid": p.device.busid,
                    "name": p.device.name,
                    "vendor": format!("{:04x}", p.device.vendor),
                    "product": format!("{:04x}", p.device.product),
                    "route": p.route,
                    "machine": p.machine,
                    "pending": p.pending,
                    "parked": p.parked,
                    "attached": p.delivery.attached(),
                })
            })
            .collect();
        let write = || -> io::Result<()> {
            fs::create_dir_all(Path::new(STATE).parent().expect("has a parent"))?;
            let tmp = format!("{STATE}.new");
            let mut f = File::create(&tmp)?;
            f.write_all(&serde_json::to_vec_pretty(&devices).map_err(io::Error::other)?)?;
            fs::rename(tmp, STATE)
        };
        if let Err(e) = write() {
            warn!(error = %e, "cannot write {STATE}");
        }
    }
}

#[cfg(test)]
mod tests;
