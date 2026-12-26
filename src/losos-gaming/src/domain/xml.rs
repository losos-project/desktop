//! The definition's XML: the machine as a whole, around its devices.

use super::devices::devices;
use super::{Os, Spec, FIRMWARE, NAME, NAMESPACE, VARIABLES};

/// The domain's XML.
#[must_use]
pub fn xml(spec: &Spec) -> String {
    let topoext = if spec.amd && spec.threads > 1 {
        "\n    <feature policy='require' name='topoext'/>"
    } else {
        ""
    };
    let vcpus = spec.cores * spec.threads;
    // Windows gets Hyper-V's interfaces, which make it fast under KVM and
    // whose vendor ID is not KVM's. Linux gets none of them, and an
    // emulated Intel IOMMU instead: Easy Anti-Cheat Linux v2 wants the
    // IOMMU on with passthrough off, and a machine has none of its own.
    // The card goes through VFIO behind it, which needs caching mode, and
    // the interrupt remapping that makes it work needs QEMU's own I/O APIC.
    let (hyperv, ioapic, clock, iommu) = match spec.os {
        Os::Windows => (
            "    <hyperv mode='custom'>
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
      <reset state='on'/>
      <vendor_id state='on' value='LososGaming'/>
    </hyperv>
",
            "",
            "  <clock offset='localtime'>
    <timer name='hypervclock' present='yes'/>
    <timer name='rtc' tickpolicy='catchup'/>
    <timer name='pit' tickpolicy='delay'/>
    <timer name='hpet' present='no'/>
  </clock>",
            "",
        ),
        Os::Linux => (
            "",
            "    <ioapic driver='qemu'/>\n",
            "  <clock offset='utc'>
    <timer name='rtc' tickpolicy='catchup'/>
    <timer name='pit' tickpolicy='delay'/>
    <timer name='hpet' present='no'/>
  </clock>",
            "\n    <iommu model='intel'>
      <driver intremap='on' caching_mode='on' iotlb='on'/>
    </iommu>",
        ),
    };
    let devices = format!("{}{iommu}", devices(spec));
    format!(
        "<domain type='kvm'>
  <name>{NAME}</name>
  <title>Gaming</title>
  <metadata>
    <pm:machine xmlns:pm='https://losos-project.github.io/xmlns/pm-machine/1'>
      <pm:label>red</pm:label>
      <pm:system>{os}</pm:system>
    </pm:machine>
    <gaming:machine xmlns:gaming='{NAMESPACE}' os='{os}' screen='{screen}' installing='{installing}'/>
  </metadata>
  <memory unit='MiB'>{memory}</memory>
  <vcpu placement='static'>{vcpus}</vcpu>
  <os>
    <type arch='x86_64' machine='q35'>hvm</type>
    <loader readonly='yes' secure='yes' type='pflash'>{FIRMWARE}</loader>
    <nvram template='{VARIABLES}'/>
    <smbios mode='host'/>
  </os>
  <features>
    <acpi/>
    <apic/>
{hyperv}{ioapic}    <kvm>
      <hidden state='on'/>
    </kvm>
    <vmport state='off'/>
    <smm state='on'/>
  </features>
  <cpu mode='host-passthrough' check='none' migratable='off'>
    <topology sockets='1' dies='1' cores='{cores}' threads='{threads}'/>
    <cache mode='passthrough'/>{topoext}
  </cpu>
{clock}
  <on_poweroff>destroy</on_poweroff>
  <on_reboot>restart</on_reboot>
  <on_crash>destroy</on_crash>
  <pm>
    <suspend-to-mem enabled='no'/>
    <suspend-to-disk enabled='no'/>
  </pm>
  <devices>{devices}
  </devices>
</domain>
",
        os = spec.os.name(),
        screen = spec.screen.name(),
        installing = if spec.installing { "yes" } else { "no" },
        memory = spec.memory_mib,
        cores = spec.cores,
        threads = spec.threads,
    )
}
