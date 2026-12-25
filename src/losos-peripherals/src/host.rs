//! The router: where each USB device goes, and getting it there.
//!
//! Devices come from two places. The USB machine holds the USB controllers
//! it is given and reports what is plugged into them (guest.rs); a device
//! there reaches its machine as a USB/IP stream the router relays between
//! two vsock connections, one to the USB machine and one to the machine it
//! goes to, or plugs into the host's own virtual controller when it is the
//! host's. The host's own controllers (keep.rs) have their ports claimed
//! (ports.rs), so a device there waits, unconfigured, until the router
//! configures it for the host or has libvirt pass it to its machine.
//!
//! Machines are lazy: none runs until a device needs it. The USB machine's
//! controllers are the host's while it is stopped, ports claimed like the
//! rest, and the first device plugged into one starts it; libvirt takes the
//! controllers from the host as it starts, and gives them back when the
//! router stops it again, a minute after its last device went. The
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

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use serde::Serialize;
use tracing::warn;

use crate::bridge::Bridged;
use crate::guest::Report;
use crate::ports::Ports;
use crate::route::Route;
use crate::uevent;
use crate::usb::Device;
use bluetooth::Bluetooth;

mod bluetooth;
mod bluetoothctl;
mod config;
mod machine;
mod own_ports;
mod place;
mod relay;
mod serve;
mod usb_machine;

pub use bluetoothctl::bluetoothctl_client;
pub use config::{Config, Disposable, Machine, UsbMachine};
pub(crate) use relay::connect_when_up;
pub use serve::serve;

/// Where a device is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Source {
    /// On one of the host's own ports.
    Host,
    /// On a controller the USB machine holds.
    UsbMachine,
}

#[derive(Clone, Debug, Serialize)]
struct Placed {
    device: Device,
    route: Route,
    /// The machine it went to; none for the host, or while it waits.
    machine: Option<String>,
    /// The disposable machine's vsock address, when it is one.
    #[serde(skip)]
    disposable: Option<u32>,
    /// Waiting for its machine to start, retried every few seconds.
    pending: bool,
    /// Waiting for its machine to be wanted: a radio while Bluetooth is
    /// off, a device on the USB machine's controller while it starts.
    parked: bool,
    /// In its machine and working: passed through, or its stream relayed
    /// and the machine's controller holding it.
    attached: bool,
    /// A relay is under way for it, so a retry must not start another.
    #[serde(skip)]
    relaying: bool,
}

enum Msg {
    Kernel(uevent::Event),
    /// Some of the kernel's events were lost.
    KernelLost,
    Usb(Report),
    UsbUp,
    UsbGone,
    SetBluetooth(bool),
    /// A device from the USB machine is in its machine now.
    Relayed(String),
    /// A device's relay ended: pulled out, or its machine went away or
    /// never listened, so it is tried again while it is still plugged in.
    RelayEnded(String),
}

struct Router {
    config: Config,
    /// For the threads the router starts, to say how they went.
    events: Sender<Msg>,
    ports: Ports,
    disks: Vec<PathBuf>,
    placed: HashMap<(Source, String), Placed>,
    free_cids: BTreeSet<u32>,
    modules: HashMap<String, Vec<String>>,
    /// The USB machine's controllers, and whether it is up and since when
    /// it has had nothing on it.
    usb_controllers: BTreeSet<String>,
    usb_up: bool,
    /// Since when it has been asked to start, until it listens.
    usb_starting: Option<Instant>,
    usb_idle: Option<Instant>,
    bluetooth: Arc<Mutex<Bluetooth>>,
    /// Each disposable machine's bridges, by its vsock address; dropping
    /// them closes their sockets.
    bridges: HashMap<u32, Vec<Bridged>>,
}

const STATE: &str = "/run/losos-peripherals/devices.json";
const DISPOSABLE: &str = "disposable-";
/// How long the USB machine runs with nothing plugged into it.
const IDLE: Duration = Duration::from_secs(60);

impl Router {
    fn save(&self) {
        let devices: Vec<serde_json::Value> = self
            .placed
            .iter()
            .map(|((source, _), p)| {
                serde_json::json!({
                    "source": source,
                    "busid": p.device.busid,
                    "name": p.device.name,
                    "vendor": format!("{:04x}", p.device.vendor),
                    "product": format!("{:04x}", p.device.product),
                    "route": p.route,
                    "machine": p.machine,
                    "pending": p.pending,
                    "parked": p.parked,
                    "attached": p.attached,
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
