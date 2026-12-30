//! The board and the firmware.

use crate::{
    Error, Result,
    definition::{Cpu, Element, Image},
};

/// What the machine starts from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Firmware {
    /// A PC's BIOS, which is part of QEMU.
    Bios,
    /// UEFI.
    Uefi {
        /// Its code, when the definition names a file.
        code: Option<String>,
        /// What its variables start as, when the definition names a file.
        template: Option<String>,
        /// The file with this machine's variables, when it names one.
        variables: Option<String>,
        /// How that file is written.
        image: Image,
        /// Whether it starts signed systems only.
        secure: bool,
    },
    /// A kernel of the computer's, started without firmware.
    Kernel {
        /// The kernel.
        kernel: String,
        /// Its first file system.
        initrd: Option<String>,
        /// Its command line.
        cmdline: String,
    },
}

/// Something a board is only when its definition asks for it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trait {
    /// The guest is not to see that it runs on KVM.
    Hidden,
    /// The firmware has a mode of its own to guard its variables with.
    Smm,
    /// Interrupts go through QEMU's own controller.
    Ioapic,
    /// It passes for the computer it runs on.
    HostIdentity,
    /// A CD goes before the disks, where no device has a turn.
    CdFirst,
}

/// The board.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Board {
    /// QEMU's name for it, with the version its guest was installed on.
    pub machine: String,
    /// What it starts from.
    pub firmware: Firmware,
    /// The Hyper-V interfaces it has, and values some of them take.
    pub hyperv: Vec<(String, Option<String>)>,
    /// What else its definition asks for.
    pub traits: Vec<Trait>,
}

impl Board {
    /// Whether it has PCI Express, as every board of this century does.
    #[must_use]
    pub fn is_express(&self) -> bool {
        self.machine.contains("q35")
    }

    /// Whether it is `wanted`.
    #[must_use]
    pub fn is(&self, wanted: Trait) -> bool {
        self.traits.contains(&wanted)
    }

    pub(super) fn read(domain: Element) -> Result<Board> {
        let missing = || Error::Definition("it has no <os>".to_owned());
        let os = domain.child("os").ok_or_else(missing)?;
        let kind = os.child("type").ok_or_else(missing)?;
        if kind.text() != Some("hvm") || kind.attribute("arch").is_some_and(|a| a != "x86_64") {
            return Err(kind.unsupported("arch"));
        }
        let mut board = Board {
            machine: Cpu::word(kind.attribute("machine").unwrap_or("q35"))?,
            firmware: Board::firmware(os)?,
            hyperv: Vec::new(),
            traits: Vec::new(),
        };
        let mut asks = |wanted, asked: bool| board.traits.extend(asked.then_some(wanted));
        asks(Trait::HostIdentity, os.of("smbios", "mode") == Some("host"));
        asks(Trait::CdFirst, os.of("boot", "dev") == Some("cdrom"));
        if let Some(features) = domain.child("features") {
            features.only(&[
                "acpi", "apic", "pae", "hyperv", "kvm", "vmport", "smm", "ioapic",
            ])?;
            let hidden = features.child("kvm").and_then(|kvm| kvm.child("hidden"));
            asks(
                Trait::Hidden,
                hidden.is_some_and(|hidden| hidden.on("state")),
            );
            let smm = features.child("smm");
            asks(
                Trait::Smm,
                smm.is_some_and(|smm| smm.attribute("state").is_none() || smm.on("state")),
            );
            asks(
                Trait::Ioapic,
                features.of("ioapic", "driver") == Some("qemu"),
            );
            board.hyperv = Board::hyperv(features)?;
        }
        let clock = domain.child("clock").into_iter();
        let mut timers = clock.flat_map(|clock| clock.each("timer"));
        if timers.any(|timer| timer.attribute("name") == Some("hypervclock") && timer.on("present"))
        {
            board.hyperv.insert(0, ("hv-time".to_owned(), None));
        }
        Ok(board)
    }

    fn firmware(os: Element) -> Result<Firmware> {
        let text = |tag| os.child(tag).and_then(Element::text).map(str::to_owned);
        if let Some(kernel) = text("kernel") {
            return Ok(Firmware::Kernel {
                kernel,
                initrd: text("initrd"),
                cmdline: text("cmdline").unwrap_or_default(),
            });
        }
        let loader = os.child("loader");
        let flash = loader.is_some_and(|loader| loader.attribute("type") == Some("pflash"));
        if os.attribute("firmware") != Some("efi") && !flash {
            return Ok(Firmware::Bios);
        }
        let asked = os.child("firmware").is_some_and(|firmware| {
            firmware.each("feature").any(|feature| {
                feature.attribute("name") == Some("secure-boot") && feature.on("enabled")
            })
        });
        Ok(Firmware::Uefi {
            code: text("loader"),
            template: os.of("nvram", "template").map(str::to_owned),
            variables: text("nvram"),
            image: Image::read(os.of("nvram", "format").unwrap_or("raw"))?,
            secure: asked || loader.is_some_and(|loader| loader.on("secure")),
        })
    }

    /// The Hyper-V interfaces, by QEMU's names for them.
    fn hyperv(features: Element) -> Result<Vec<(String, Option<String>)>> {
        let Some(hyperv) = features.child("hyperv") else {
            return Ok(Vec::new());
        };
        let mut asked = Vec::new();
        for interface in hyperv.all().filter(|interface| interface.on("state")) {
            let (name, value) = match interface.tag() {
                "relaxed" => ("hv-relaxed", None),
                "vapic" => ("hv-vapic", None),
                "vpindex" => ("hv-vpindex", None),
                "runtime" => ("hv-runtime", None),
                "synic" => ("hv-synic", None),
                "stimer" => ("hv-stimer", None),
                "reset" => ("hv-reset", None),
                "frequencies" => ("hv-frequencies", None),
                "reenlightenment" => ("hv-reenlightenment", None),
                "tlbflush" => ("hv-tlbflush", None),
                "ipi" => ("hv-ipi", None),
                "evmcs" => ("hv-evmcs", None),
                "avic" => ("hv-avic", None),
                "spinlocks" => ("hv-spinlocks", interface.attribute("retries")),
                "vendor_id" => ("hv-vendor-id", interface.attribute("value")),
                other => return Err(Error::Unsupported(format!("Hyper-V's {other}"))),
            };
            asked.push((name.to_owned(), value.map(Cpu::word).transpose()?));
        }
        Ok(asked)
    }
}
