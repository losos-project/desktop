//! The small closed sets a machine is described with.

use std::str::FromStr;

/// The colour a machine's windows are framed in: Qubes OS's eight, in its order.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Label {
    Red,
    Orange,
    Yellow,
    Green,
    #[default]
    Gray,
    Blue,
    Purple,
    Black,
}

impl Label {
    /// Every label, in Qubes OS's order.
    pub const ALL: [Self; 8] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Gray,
        Self::Blue,
        Self::Purple,
        Self::Black,
    ];

    /// The name `--label` takes and a machine's definition records.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Gray => "gray",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Black => "black",
        }
    }
}

impl FromStr for Label {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|label| label.name() == name)
            .ok_or_else(|| {
                format!(
                    "`{name}` is not a label; one of {}",
                    Self::ALL.map(Self::name).join(", ")
                )
            })
    }
}

/// What a machine that installs from CDs runs. It decides the devices it gets.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum System {
    /// Linux, or anything else that brings its own virtio drivers.
    #[default]
    Linux,
    /// Windows: a driver CD, Hyper-V's enlightenments, a TPM, a screen.
    Windows,
}

impl System {
    /// The name `--system` takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Windows => "windows",
        }
    }
}

impl FromStr for System {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        match name {
            "linux" => Ok(Self::Linux),
            "windows" => Ok(Self::Windows),
            _ => Err(format!("`{name}` is not a system; linux or windows")),
        }
    }
}

/// The firmware a template boots with.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Firmware {
    /// UEFI without Secure Boot, which every image of ours uses.
    #[default]
    Uefi,
    /// A legacy PC BIOS, on x86-64 only.
    Bios,
}

impl FromStr for Firmware {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        match name {
            "uefi" => Ok(Self::Uefi),
            "bios" => Ok(Self::Bios),
            _ => Err(format!("`{name}` is not a firmware; uefi or bios")),
        }
    }
}

/// How a disk image is laid out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiskFormat {
    /// The disk's bytes, one for one.
    Raw,
    /// QEMU's copy-on-write format.
    Qcow2,
}

impl DiskFormat {
    /// The name QEMU and libvirt spell it with.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Qcow2 => "qcow2",
        }
    }
}
