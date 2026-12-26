//! The part of nmcli's language the host's programs speak, read and printed
//! the way NetworkManager's own nmcli does it, so they cannot tell the
//! difference: derisk's Network pages and first-boot setup
//! (derisk-install's network.rs and wifi.rs), Danube's captive portal
//! watch, and a person at a terminal asking the usual questions. Anything
//! else is refused with a sentence saying where it is not available, rather
//! than half done.

mod parse;
mod print;

pub use parse::{parse, passwd_file_psk};
pub use print::{bars, escape, format, hex, Row};

/// A request, as read from nmcli's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// `nmcli general [status]`.
    General,
    /// `nmcli device [status]`.
    Devices,
    /// `nmcli device wifi [list] [ifname X] [--rescan yes|no|auto]`.
    WifiList {
        ifname: Option<String>,
        rescan: bool,
    },
    /// `nmcli device wifi rescan [ifname X]`.
    WifiRescan { ifname: Option<String> },
    /// `nmcli connection [show]`.
    Connections,
    /// `nmcli connection show [uuid|id] X`.
    Connection { key: Key },
    /// `nmcli connection add type wifi ...`.
    Add(Add),
    /// `nmcli connection up [uuid|id] X [ifname Y] [passwd-file F]`.
    Up {
        key: Key,
        passwd_file: Option<String>,
    },
    /// `nmcli connection down [uuid|id] X`.
    Down { key: Key },
    /// `nmcli connection delete [uuid|id] X`.
    Delete { key: Key },
    /// `nmcli device disconnect X` / `nmcli device connect X`.
    DeviceConnect { device: String, connect: bool },
    /// `nmcli radio wifi [on|off]`.
    Radio { on: Option<bool> },
    /// `nmcli monitor`.
    Monitor,
}

/// How a connection is named on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Uuid(String),
    Id(String),
}

/// `nmcli connection add type wifi`'s settings that this machine keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Add {
    pub ifname: Option<String>,
    pub name: Option<String>,
    pub ssid: String,
    pub save: bool,
    /// `wifi-sec.key-mgmt`: none, wpa-psk, sae or owe.
    pub key_mgmt: Option<String>,
    /// `wifi-sec.pmf`: required, optional or disable.
    pub pmf: Option<String>,
    /// `wifi-sec.psk`, when given on the command line rather than through a
    /// passwd-file.
    pub psk: Option<String>,
}

/// How the answer is printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// `-t`: values only, separated by colons.
    pub terse: bool,
    /// `-f`/`-g`: which fields, in order.
    pub fields: Option<Vec<String>>,
    /// `-g`: values only, no header, even without `-t`.
    pub values_only: bool,
}

/// The whole command line: how to print and what to do. `wait` is
/// `--wait`'s seconds, which `connection up` waits for at most.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub output: Output,
    pub wait: Option<u32>,
    pub request: Request,
}
