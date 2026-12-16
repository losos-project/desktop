//! The machine type, firmware, processor and clock of a definition.

use miette::miette;

use crate::{Firmware, Source, Spec};

/// The Hyper-V enlightenments a Windows guest is given under KVM: the set
/// libvirt's and virt-manager's own Windows defaults use.
const HYPERV: &str = "
    <hyperv mode='custom'>
      <relaxed state='on'/>
      <vapic state='on'/>
      <spinlocks state='on' retries='8191'/>
      <vpindex state='on'/>
      <runtime state='on'/>
      <synic state='on'/>
      <stimer state='on'/>
      <frequencies state='on'/>
      <tlbflush state='on'/>
      <ipi state='on'/>
    </hyperv>
    <vmport state='off'/>";

/// libvirt picks the firmware file itself, from the descriptors QEMU installs,
/// and keeps the machine's own copy of the variables. Secure Boot is off: the
/// template's boot loader is whatever its maker signed it with, if anything,
/// and the host's keys would refuse it. Windows 11's Setup asks for Secure Boot
/// too, and the answer file the host's drivers CD carries tells it not to.
const UEFI: &str = " firmware='efi'>
    <firmware>
      <feature enabled='no' name='secure-boot'/>
    </firmware";

/// The parts of a definition that depend on the architecture, the firmware,
/// KVM and Windows.
pub struct Board {
    pub arch: &'static str,
    pub machine: &'static str,
    pub kind: &'static str,
    pub cpu: &'static str,
    pub firmware: &'static str,
    pub features: String,
    pub clock: String,
}

impl Board {
    /// The board `spec` runs on.
    ///
    /// # Errors
    /// The host's architecture is not one machines run on, or the firmware or
    /// system does not exist there.
    pub fn of(spec: &Spec) -> miette::Result<Self> {
        let (arch, machine) = match spec.arch.as_str() {
            "x86_64" => ("x86_64", "q35"),
            "aarch64" => ("aarch64", "virt"),
            other => return Err(miette!("libvirt machines on {other} are not supported")),
        };
        if spec.source.is_windows() && arch != "x86_64" {
            return Err(miette!("Windows machines on {arch} are not supported"));
        }
        let firmware = match (Self::firmware_of(&spec.source), arch) {
            (Firmware::Uefi, _) => UEFI,
            (Firmware::Bios, "x86_64") => "",
            (Firmware::Bios, _) => {
                return Err(miette!("an {arch} machine cannot boot from a BIOS"));
            }
        };
        // Without KVM, QEMU emulates the processor; `maximum` gives the guest
        // every feature it can emulate, which an arm64 machine needs to have a
        // CPU at all.
        let (kind, cpu) = if spec.kvm {
            ("kvm", "host-passthrough")
        } else {
            ("qemu", "maximum")
        };
        let windows = spec.source.is_windows();
        let mut features = if arch == "x86_64" {
            "<acpi/>\n    <apic/>".to_owned()
        } else {
            "<acpi/>\n    <gic version='3'/>".to_owned()
        };
        // Windows runs far faster when told it is under a hypervisor; KVM
        // implements the shortcuts Hyper-V gives it, and TCG does not.
        if windows && spec.kvm {
            features.push_str(HYPERV);
        }
        Ok(Self {
            arch,
            machine,
            kind,
            cpu,
            firmware,
            features,
            clock: Self::clock(windows, spec.kvm),
        })
    }

    /// The firmware a machine boots with: the template's, and UEFI for CDs,
    /// since Windows 11 will not install from a BIOS and nothing else that
    /// comes on a CD today needs one.
    fn firmware_of(source: &Source) -> Firmware {
        match source {
            Source::Template(template) => template.firmware,
            Source::Installer { .. } => Firmware::Uefi,
        }
    }

    /// Windows keeps the hardware clock in local time, and Hyper-V's clock is
    /// the one of its own it trusts under KVM.
    fn clock(windows: bool, kvm: bool) -> String {
        if !windows {
            return "<clock offset='utc'/>".to_owned();
        }
        let hyperv = if kvm {
            "\n    <timer name='hypervclock' present='yes'/>"
        } else {
            ""
        };
        format!(
            "<clock offset='localtime'>{hyperv}
    <timer name='rtc' tickpolicy='catchup'/>
    <timer name='pit' tickpolicy='delay'/>
    <timer name='hpet' present='no'/>
  </clock>"
        )
    }
}
