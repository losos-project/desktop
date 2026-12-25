//! What the NixOS configuration tells the router: the machines there are,
//! and what a disposable one is made from.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::bridge::Bridge;
use crate::route::Route;

/// A service machine: its libvirt name, its vsock address, and the unit
/// that starts and stops it.
#[derive(Clone, Debug, Deserialize)]
pub struct Machine {
    pub name: String,
    pub cid: u32,
    pub unit: String,
}

/// The USB machine, and the PCI functions it is given.
#[derive(Clone, Debug, Deserialize)]
pub struct UsbMachine {
    #[serde(flatten)]
    pub machine: Machine,
    /// Where the passthrough unit writes its hostdev definitions, which
    /// name the controllers.
    pub devices: PathBuf,
}

/// What the NixOS configuration tells the router (nixos/modules/peripherals-router.nix).
#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    /// The USB machine, when this computer has one.
    pub usb: Option<UsbMachine>,
    pub network: Machine,
    pub bluetooth: Machine,
    pub storage: Machine,
    /// The definition disposable machines are made from (machines.rs).
    pub disposable: PathBuf,
    /// The definitions for routes whose devices need a machine with more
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
    /// Its definition, filled in as the BusyBox one's is.
    pub template: PathBuf,
    #[serde(default)]
    pub bridges: Vec<Bridge>,
}
