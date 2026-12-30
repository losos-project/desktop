//! A machine's persistent definition, and the volumes it lives on.

mod board;
mod devices;
mod service;

pub use service::ServiceMark;

use miette::miette;

use crate::{Names, Source, Spec};
use board::Board;
use devices::Devices;

/// Text made safe to put in XML.
pub struct Xml;

impl Xml {
    /// `text` with what XML reserves written as entities.
    #[must_use]
    pub fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\'', "&apos;")
            .replace('"', "&quot;")
    }
}

/// The definition of one machine, whose disk is the volume `disk`.
pub struct Definition<'a> {
    pub spec: &'a Spec,
    pub disk: &'a str,
}

impl Definition<'_> {
    /// The XML the machine is kept as, which is libvirt's.
    ///
    /// A modern PC (q35), UEFI unless the template boots from a BIOS, and
    /// nothing a desktop guest does not use.
    ///
    /// # Errors
    /// The architecture, firmware or system cannot be had, or an installer has
    /// no CD.
    pub fn render(&self) -> miette::Result<String> {
        let spec = self.spec;
        let board = Board::of(spec)?;
        let devices = Devices { spec };
        let (origin, title) = self.origin()?;
        Ok(format!(
            "<domain type='{kind}'>
  <name>{name}</name>
  <title>{title}</title>
  <metadata>
    <pm:machine xmlns:pm='{ns}'>
      <pm:label>{label}</pm:label>
      {origin}
    </pm:machine>
  </metadata>
  <memory unit='MiB'>{memory}</memory>
  <vcpu>{cpus}</vcpu>
  <os{firmware}>
    <type arch='{arch}' machine='{machine}'>hvm</type>
  </os>
  <features>
    {features}
  </features>
  <cpu mode='{cpu}'/>
  {clock}
  <on_poweroff>destroy</on_poweroff>
  <on_reboot>restart</on_reboot>
  <on_crash>destroy</on_crash>
  <devices>
    <disk type='volume' device='disk'>
      <!-- discard='unmap' hands what the guest frees back to the host. -->
      <driver name='qemu' type='qcow2' discard='unmap'/>
      <source pool='{pool}' volume='{disk}'/>{layer}
      <target dev='{target}' bus='virtio'/>{disk_boot}
    </disk>{cds}
    <interface type='network'>
      <source network='{network}'/>
      <model type='virtio'/>
    </interface>
    <!-- The QEMU guest agent: how the host starts a program in the guest. -->
    <channel type='unix'>
      <target type='virtio' name='org.qemu.guest_agent.0'/>
    </channel>{vsock}{tpm}{screen}
    <serial type='pty'>
      <target port='0'/>
    </serial>
    <console type='pty'/>
    <rng model='virtio'>
      <backend model='random'>/dev/urandom</backend>
    </rng>
    <memballoon model='virtio'/>
    <controller type='usb' model='{usb}'/>
  </devices>
</domain>
",
            kind = board.kind,
            name = Xml::escape(&spec.name),
            title = Xml::escape(&title),
            ns = Names::NAMESPACE,
            label = spec.label.name(),
            memory = spec.memory_mib,
            cpus = spec.cpus,
            firmware = board.firmware,
            arch = board.arch,
            machine = board.machine,
            features = board.features,
            cpu = board.cpu,
            clock = board.clock,
            pool = Names::POOL,
            disk = Xml::escape(self.disk),
            layer = devices.layer(),
            target = Names::DISK_TARGET,
            disk_boot = devices.disk_boot(),
            cds = devices.cds(),
            network = Names::NETWORK,
            vsock = devices.vsock(),
            tpm = devices.tpm(),
            screen = devices.screen(),
            usb = devices.usb(),
        ))
    }

    /// What the machine was made from, for `<metadata>`, and its title.
    fn origin(&self) -> miette::Result<(String, String)> {
        let spec = self.spec;
        let label = spec.label.name();
        match &spec.source {
            Source::Template(template) => Ok((
                format!(
                    "<pm:template name='{}' digest='{}'/>",
                    Xml::escape(&template.name),
                    Xml::escape(&template.digest)
                ),
                format!("{label}, from {}", template.name),
            )),
            Source::Installer { system, media } => {
                let first = media.first().ok_or_else(|| {
                    miette!("a machine that installs from CDs needs at least one CD")
                })?;
                let system = system.name();
                let origin = std::iter::once(format!("<pm:system>{system}</pm:system>"))
                    .chain(media.iter().map(|media| {
                        format!(
                            "<pm:media name='{}' digest='{}'/>",
                            Xml::escape(&media.name),
                            Xml::escape(&media.digest)
                        )
                    }))
                    .collect::<Vec<_>>()
                    .join("\n      ");
                Ok((origin, format!("{label}, {system} from {}", first.name)))
            }
        }
    }
}
