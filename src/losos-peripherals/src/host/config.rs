//! What the NixOS configuration tells the router: the machines there are,
//! and what a disposable one is made from.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::bridge::Bridge;
use crate::route::Route;

/// A service machine: its name, its vsock address, and the unit
/// that starts and stops it.
#[derive(Clone, Debug, Deserialize)]
pub struct Machine {
    pub name: String,
    pub cid: u32,
    pub unit: String,
}

/// A USB machine, and the PCI functions it is given.
#[derive(Clone, Debug, Deserialize)]
pub struct UsbMachine {
    #[serde(flatten)]
    pub machine: Machine,
    /// The file where the passthrough unit lists them, one address a line.
    pub devices: PathBuf,
    /// Whether it runs for as long as the PC does, once it has any.
    #[serde(default)]
    stays: bool,
}

impl UsbMachine {
    /// Whether it is never stopped for having nothing plugged into it.
    #[must_use]
    pub fn stays(&self) -> bool {
        self.stays
    }
}

/// What the NixOS configuration tells the router (nixos/modules/peripherals-router.nix).
#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    /// The USB machines, where this computer has any.
    #[serde(default)]
    pub usb: Vec<UsbMachine>,
    pub network: Machine,
    pub bluetooth: Machine,
    pub storage: Machine,
    /// The template unit disposable machines are instances of (machines.rs).
    pub disposable: String,
    /// The template units for routes whose devices need a machine with more
    /// in it, and what of each the host reaches.
    #[serde(default)]
    pub disposables: HashMap<Route, Disposable>,
    /// The vsock addresses disposable machines are given, first to last.
    pub disposable_cids: (u32, u32),
    /// Where the router keeps whether Bluetooth is on, across boots.
    pub state: PathBuf,
    /// The socket `losos-peripherals bluetoothctl` connects to.
    pub control: PathBuf,
}

/// A disposable machine with a stack of its own for its device.
#[derive(Clone, Debug, Deserialize)]
pub struct Disposable {
    /// Its template unit.
    pub unit: String,
    #[serde(default)]
    pub bridges: Vec<Bridge>,
}
