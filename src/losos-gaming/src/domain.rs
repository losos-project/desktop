//! The gaming machine's definition, in libvirt's XML, which every definition is in.
//!
//! A Windows PC as close to the person's own as QEMU makes it, because
//! the games it is for check: their anti-cheat looks for signs of a virtual
//! machine and some refuse to start in one (docs/gaming-machine.md says
//! which signs remain). So KVM hides its signature, Hyper-V's vendor ID is
//! not KVM's, the firmware tables carry the host's own maker, model and
//! serial, the processor is the host's own, and no device is a virtio one,
//! whose Red Hat vendor ID names the hypervisor: the disk is SATA, the
//! network card an Intel e1000e and the sound Intel HDA, all of which
//! Windows drives without a drivers CD. Secure Boot with Microsoft's keys
//! and a TPM are on, which Windows 11 and several anti-cheats require.
//!
//! The picture comes out of the card: on a screen plugged into it, or
//! through Looking Glass, which copies each frame the card draws into
//! memory the host shares with the machine (an IVSHMEM device over
//! /dev/shm/looking-glass) and shows it in a window on the desktop.

mod devices;
mod xml;

pub use xml::xml;

/// The machine's name.
pub const NAME: &str = "gaming";
/// Its disk, a qcow2 image among the machines' disks.
pub const DISK: &str = "losos-gaming.qcow2";
/// The XML namespace of what this program records in its `<metadata>`.
pub const NAMESPACE: &str = "https://losos-project.github.io/xmlns/gaming-machine/1";
/// OVMF built for Secure Boot, and the variables it starts from, with
/// Microsoft's keys enrolled (gaming.nix links both from nixpkgs'
/// `OVMFFull`). Named here rather than taken from QEMU's own
/// firmware, none of which has the keys Windows' boot loader is signed
/// with.
pub const FIRMWARE: &str = "/etc/losos-gaming/OVMF_CODE.fd";
pub const VARIABLES: &str = "/etc/losos-gaming/OVMF_VARS.ms.fd";
/// Looking Glass's shared memory, which gaming.nix makes for the
/// administrators who may run the machine. 128 MiB holds two frames of 4K
/// at 32 bits.
pub const SHARED: &str = "/dev/shm/looking-glass";
pub const SHARED_MIB: u32 = 128;

/// What runs in the machine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Os {
    /// Windows, installed by the person from Microsoft's ISO.
    Windows,
    /// Ubuntu, provisioned by cloud-init (linux.rs) to meet Easy
    /// Anti-Cheat Linux v2's requirements for Fortnite.
    Linux,
}

impl Os {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Os::Windows => "windows",
            Os::Linux => "linux",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "windows" => Some(Os::Windows),
            "linux" => Some(Os::Linux),
            _ => None,
        }
    }
}

/// Where the machine's picture goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Screen {
    /// A window on the desktop, through Looking Glass, whose client sends
    /// the keyboard and pointer back over SPICE.
    LookingGlass,
    /// A screen plugged into the card. The keyboard and pointer go to the
    /// machine through evdev, and both Ctrl keys at once bring them back.
    Monitor,
}

impl Screen {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Screen::LookingGlass => "looking-glass",
            Screen::Monitor => "monitor",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "looking-glass" => Some(Screen::LookingGlass),
            "monitor" => Some(Screen::Monitor),
            _ => None,
        }
    }
}

/// Everything the definition depends on.
#[derive(Clone, Debug)]
pub struct Spec {
    pub os: Os,
    pub memory_mib: u64,
    pub cores: u32,
    /// Threads per core: 2 where the host has SMT, so Windows schedules
    /// the pairs the way it would on the bare processor.
    pub threads: u32,
    /// The host's CPU is AMD's, whose SMT topology QEMU passes only with
    /// `topoext` asked for.
    pub amd: bool,
    /// The card's PCI functions, already on vfio-pci.
    pub functions: Vec<String>,
    /// USB game pads, `(vendor, product)`, handed over as the machine
    /// starts.
    pub pads: Vec<(u16, u16)>,
    /// With [`Screen::Monitor`], the keyboards' and pointers' event
    /// devices, by-id.
    pub inputs: Vec<Input>,
    pub screen: Screen,
    /// Until Windows has the card's driver and Looking Glass's host, the
    /// machine also has an emulated screen to install them on.
    pub installing: bool,
    /// The CD volumes Windows installs from, while installing.
    pub media: Vec<String>,
}

/// An event device handed to the machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Input {
    pub path: String,
    /// Keyboards carry the grab toggle, and the repeat QEMU must not add
    /// to Windows' own.
    pub keyboard: bool,
}

/// What a previous definition recorded: its system, its screen and
/// whether it is still installing.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Recorded {
    pub os: Option<Os>,
    pub screen: Option<Screen>,
    pub installing: Option<bool>,
}

/// What the definition `kept` recorded.
#[must_use]
pub fn recorded(kept: &str) -> Recorded {
    let own = kept.split("<gaming:machine").nth(1).unwrap_or_default();
    let metadata = own.split('>').next().unwrap_or_default();
    let attr = |name: &str| {
        let start = metadata
            .find(&format!(" {name}='"))
            .map(|i| i + name.len() + 3)
            .or_else(|| {
                metadata
                    .find(&format!(" {name}=\""))
                    .map(|i| i + name.len() + 3)
            })?;
        let rest = &metadata[start..];
        Some(&rest[..rest.find(['\'', '"'])?])
    };
    Recorded {
        os: attr("os").and_then(Os::parse),
        screen: attr("screen").and_then(Screen::parse),
        installing: attr("installing").map(|v| v == "yes"),
    }
}
