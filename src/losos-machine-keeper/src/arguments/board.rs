//! The board, the firmware, the processors and the clock.

use std::fmt::Write;

use serde_json::json;

use super::{Access, Arguments, Given};
use crate::{
    Error, Result,
    definition::{Bridge, Definition, Extra, Firmware, Trait},
};

impl Arguments {
    pub(super) fn board(&mut self, machine: &Definition, given: &Given) -> Result<()> {
        self.say(&[
            "-name",
            &format!("guest={}", Arguments::quoted(machine.name())),
        ]);
        if let Some(uuid) = machine.uuid() {
            self.say(&["-uuid", uuid]);
        }
        self.say(&[
            "-nodefaults",
            "-no-user-config",
            // QEMU's own system call filter, beside systemd's.
            "-sandbox",
            "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
            "-accel",
            if given.kvm { "kvm" } else { "tcg" },
            "-m",
            &format!("{}M", machine.memory()),
            "-boot",
            "strict=on",
        ]);
        self.json(
            "-object",
            &json!({
                "qom-type": "memory-backend-ram", "id": "memory", "size": machine.memory() << 20,
            }),
        );
        self.processors(machine, given);
        self.clock(machine, given);
        let mut board = format!(
            "{},memory-backend=memory,vmport=off,dump-guest-core=off",
            machine.board().machine()
        );
        if !machine.clock().hpet() {
            board.push_str(",hpet=off");
        }
        if machine.board().is(Trait::Ioapic) {
            board.push_str(",kernel-irqchip=split");
        }
        board.push_str(if machine.board().is(Trait::Smm) {
            ",smm=on"
        } else {
            ",smm=off"
        });
        board.push_str(&self.firmware(machine, given)?);
        self.say(&["-machine", &board]);
        for described in &given.identity {
            self.say(&["-smbios", described]);
        }
        if machine.devices().has(Extra::Iommu) {
            // Before the devices behind it.
            self.device(
                json!({
                    "driver": "intel-iommu", "id": "iommu", "intremap": "on",
                    "caching-mode": true, "device-iotlb": true,
                }),
                None,
            );
        }
        self.bridges(machine);
        Ok(())
    }

    fn processors(&mut self, machine: &Definition, given: &Given) {
        let cpu = machine.cpu();
        let mut model = match cpu.model() {
            Some(model) => model.to_owned(),
            None if given.kvm => "host,migratable=off".to_owned(),
            None => "max".to_owned(),
        };
        for (feature, wanted) in cpu.features() {
            let _ = write!(model, ",{feature}={}", if *wanted { "on" } else { "off" });
        }
        // Emulation has none of what follows.
        if given.kvm {
            if cpu.caches() {
                model.push_str(",host-cache-info=on,l3-cache=off");
            }
            if machine.board().is(Trait::Hidden) {
                model.push_str(",kvm=off");
            }
            for (interface, value) in machine.board().hyperv() {
                let value = value.as_deref().unwrap_or("on");
                let _ = write!(model, ",{interface}={value}");
            }
        }
        let count = machine.cpus().count();
        let mut smp = count.to_string();
        if let Some((cores, threads)) = machine.cpus().cores() {
            let socket = cores.saturating_mul(threads).max(1);
            let sockets = count.div_ceil(socket);
            let _ = write!(smp, ",sockets={sockets},cores={cores},threads={threads}");
        }
        self.say(&["-cpu", &model, "-smp", &smp]);
    }

    fn clock(&mut self, machine: &Definition, given: &Given) {
        let clock = machine.clock();
        let base = if clock.local() { "localtime" } else { "utc" };
        if clock.catches_up() {
            self.say(&["-rtc", &format!("base={base},driftfix=slew")]);
            if given.kvm {
                self.say(&["-global", "kvm-pit.lost_tick_policy=delay"]);
            }
        } else {
            self.say(&["-rtc", &format!("base={base}")]);
        }
    }

    /// The firmware, and what it adds to the board.
    fn firmware(&mut self, machine: &Definition, given: &Given) -> Result<String> {
        match machine.board().firmware() {
            Firmware::Bios => Ok(String::new()),
            Firmware::Kernel {
                kernel,
                initrd,
                cmdline,
            } => {
                self.say(&["-kernel", kernel, "-append", cmdline]);
                if let Some(initrd) = initrd {
                    self.say(&["-initrd", initrd]);
                }
                Ok(String::new())
            }
            Firmware::Uefi { secure, image, .. } => {
                let (code, variables) = given.firmware.as_ref().ok_or_else(|| {
                    Error::Conflict("the machine's firmware is not there".to_owned())
                })?;
                if *secure {
                    self.say(&["-global", "driver=cfi.pflash01,property=secure,value=on"]);
                }
                self.json(
                    "-blockdev",
                    &json!({
                        "driver": "raw", "node-name": "firmware", "read-only": true,
                        "file": { "driver": "file", "filename": code },
                    }),
                );
                let variables = self.file(variables, Access::Write);
                self.json(
                    "-blockdev",
                    &json!({
                        "driver": image.name(), "node-name": "variables",
                        "file": { "driver": "file", "filename": variables },
                    }),
                );
                Ok(",pflash0=firmware,pflash1=variables".to_owned())
            }
        }
    }

    /// The ports and bridges its devices' places name.
    fn bridges(&mut self, machine: &Definition) {
        for controller in machine.devices().controllers() {
            let id = format!("pci.{}", controller.index());
            let bridge = match controller.kind() {
                Bridge::RootPort { chassis, port } => json!({
                    "driver": "pcie-root-port", "id": id, "chassis": chassis, "port": port,
                }),
                Bridge::ToPci => json!({ "driver": "pcie-pci-bridge", "id": id }),
                Bridge::Pci { chassis } => json!({
                    "driver": "pci-bridge", "id": id, "chassis_nr": chassis,
                }),
            };
            self.device(bridge, controller.address());
        }
    }
}
