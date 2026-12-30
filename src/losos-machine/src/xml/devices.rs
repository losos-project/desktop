//! The devices of a definition that depend on what the machine is for.

use crate::{Media, Names, Source, Spec, Xml};

/// The devices of one machine.
pub struct Devices<'a> {
    pub spec: &'a Spec,
}

impl Devices<'_> {
    /// The template that the disk is a layer over: said here, so that nothing
    /// written in the disk itself chooses what is read under it.
    pub fn layer(&self) -> String {
        let Source::Template(template) = &self.spec.source else {
            return String::new();
        };
        format!(
            "
      <backingStore type='volume'>
        <format type='{format}'/>
        <source pool='{pool}' volume='{volume}'/>
        <backingStore/>
      </backingStore>",
            format = template.format.name(),
            pool = Names::POOL,
            volume = Xml::escape(&Names::template(template)),
        )
    }

    /// The disk boots first, so a machine whose system is installed starts it,
    /// and an empty one falls through to its first CD: an installer that boots
    /// its own menu again on every restart would never let the system it
    /// installed start.
    pub fn disk_boot(&self) -> &'static str {
        match self.spec.source {
            Source::Installer { .. } => "\n      <boot order='1'/>",
            Source::Template(_) => "",
        }
    }

    /// The CDs, on SATA, which every installer has a driver for, Windows'
    /// included.
    pub fn cds(&self) -> String {
        let Source::Installer { media, .. } = &self.spec.source else {
            return String::new();
        };
        media
            .iter()
            .enumerate()
            .fold(String::new(), |mut all, (index, media)| {
                all.push_str(&Self::cd(index, media));
                all
            })
    }

    /// The `index`th CD: the first is what an empty disk falls through to.
    fn cd(index: usize, media: &Media) -> String {
        let boot = if index == 0 {
            "\n      <boot order='2'/>"
        } else {
            ""
        };
        format!(
            "
    <disk type='volume' device='cdrom'>
      <driver name='qemu' type='raw'/>
      <source pool='{pool}' volume='{volume}'/>
      <target dev='sd{letter}' bus='sata'/>
      <readonly/>{boot}
    </disk>",
            pool = Names::POOL,
            volume = Xml::escape(&Names::media(media)),
            letter = char::from(b'a' + u8::try_from(index % 26).unwrap_or(0)),
        )
    }

    /// Windows has nothing to listen on a vsock with; every other guest may
    /// run the waypipe server that sends its windows to the desktop over one.
    pub fn vsock(&self) -> &'static str {
        if self.spec.source.is_windows() {
            return "";
        }
        "
    <!-- How the guest's windows reach the host's desktop. The host
         picks the address when the machine starts, and knows by it which
         machine calls, since the guest cannot choose its own. -->
    <vsock model='virtio'>
      <cid auto='yes'/>
    </vsock>"
    }

    /// Windows 11 will not install without a TPM 2.0.
    pub fn tpm(&self) -> &'static str {
        if !self.spec.source.is_windows() {
            return "";
        }
        "
    <!-- Windows 11 will not install without a TPM 2.0; its state is
         deleted with the machine. -->
    <tpm model='tpm-crb'>
      <backend type='emulator' version='2.0'/>
    </tpm>"
    }

    /// The USB controller: only an installer has anything to plug into it.
    pub fn usb(&self) -> &'static str {
        match self.spec.source {
            Source::Installer { .. } => "qemu-xhci",
            Source::Template(_) => "none",
        }
    }

    /// The screen. A machine made from a template has none, because its
    /// windows reach the desktop over vsock; on a host with a GPU it has
    /// the GPU's own GL instead. An installer has a screen and a tablet to show itself
    /// with, and to show Windows' whole desktop once it is installed.
    pub fn screen(&self) -> String {
        if matches!(self.spec.source, Source::Installer { .. }) {
            return "
    <!-- The screen, shown by a viewer over a socket of the host, and never on a
         port. -->
    <graphics type='spice'>
      <listen type='none'/>
    </graphics>
    <!-- The SPICE agent's channel: the desktop's one clipboard reaches the
         guest through the viewer, as it reaches every other window, while
         the viewer has the keyboard. The guest tools install the agent. -->
    <channel type='spicevmc'>
      <target type='virtio' name='com.redhat.spice.0'/>
    </channel>
    <video>
      <model type='virtio' heads='1' primary='yes'/>
    </video>
    <!-- A USB tablet rather than a virtio one, which Windows Setup has no driver
         for: the pointer is where the host's is, with nothing to capture. -->
    <input type='tablet' bus='usb'/>"
                .to_owned();
        }
        let Some(node) = &self.spec.render_node else {
            return String::new();
        };
        format!(
            "
    <!-- VirGL: the guest's OpenGL renders on the host's GPU, and its windows
         reach the desktop over vsock as GPU buffers. No screen to show, so
         egl-headless rather than SPICE, and no port. -->
    <graphics type='egl-headless'>
      <gl rendernode='{}'/>
    </graphics>
    <video>
      <model type='virtio' heads='1' primary='yes'>
        <acceleration accel3d='yes'/>
      </model>
    </video>",
            Xml::escape(node)
        )
    }
}
