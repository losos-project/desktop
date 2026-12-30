//! The definition's devices: disks, the card and game pads, and where the
//! picture goes.

use std::fmt::Write;

use super::{Screen, Spec, DISK, SHARED_MIB};

/// What goes between `<devices>` and `</devices>`.
pub(super) fn devices(spec: &Spec) -> String {
    let mut devices = String::new();
    disks(&mut devices, spec);
    devices.push_str(
        "
    <interface type='network'>
      <source network='default'/>
      <model type='e1000e'/>
    </interface>
    <tpm model='tpm-crb'>
      <backend type='emulator' version='2.0'/>
    </tpm>",
    );
    passed_through(&mut devices, spec);
    screen(&mut devices, spec);
    let video = if spec.installing { "vga" } else { "none" };
    let _ = write!(
        devices,
        "
    <video>
      <model type='{video}'/>
    </video>
    <memballoon model='none'/>"
    );
    devices
}

/// The disk, and while installing the CDs.
fn disks(devices: &mut String, spec: &Spec) {
    let _ = write!(
        devices,
        "
    <disk type='volume' device='disk'>
      <driver name='qemu' type='qcow2' cache='none' io='native' discard='unmap'/>
      <source pool='default' volume='{DISK}'/>
      <target dev='sda' bus='sata'/>
      <boot order='1'/>
    </disk>"
    );
    if spec.installing {
        for (i, volume) in spec.media.iter().enumerate() {
            let letter = char::from(b'b' + u8::try_from(i).unwrap_or(24).min(24));
            let boot = if i == 0 {
                "\n      <boot order='2'/>"
            } else {
                ""
            };
            let _ = write!(
                devices,
                "
    <disk type='volume' device='cdrom'>
      <driver name='qemu' type='raw'/>
      <source pool='default' volume='{}'/>
      <target dev='sd{letter}' bus='sata'/>
      <readonly/>{boot}
    </disk>",
                escape(volume)
            );
        }
    }
}

/// The card's functions and the game pads.
fn passed_through(devices: &mut String, spec: &Spec) {
    for f in &spec.functions {
        let Some((domain, bus, slot, function)) = split(f) else {
            continue;
        };
        // Not managed: gaming.nix's boot unit has the card on vfio-pci
        // already, and the keeper must not hand it back to a host driver when
        // the machine stops.
        let _ = write!(
            devices,
            "
    <hostdev mode='subsystem' type='pci' managed='no'>
      <source>
        <address domain='0x{domain}' bus='0x{bus}' slot='0x{slot}' function='0x{function}'/>
      </source>
    </hostdev>"
        );
    }
    if !spec.pads.is_empty() {
        devices.push_str("\n    <controller type='usb' model='qemu-xhci'/>");
    }
    for (vendor, product) in &spec.pads {
        let _ = write!(
            devices,
            "
    <hostdev mode='subsystem' type='usb' managed='yes'>
      <source startupPolicy='optional'>
        <vendor id='0x{vendor:04x}'/>
        <product id='0x{product:04x}'/>
      </source>
    </hostdev>"
        );
    }
}

/// Looking Glass's memory and SPICE, or a monitor's keyboard and pointer.
fn screen(devices: &mut String, spec: &Spec) {
    match spec.screen {
        Screen::LookingGlass => {
            // The client's keyboard, pointer and sound: SPICE on the
            // loopback only, with its own picture, which has nothing to
            // show, uncompressed.
            let _ = write!(
                devices,
                "
    <graphics type='spice' autoport='yes'>
      <listen type='address' address='127.0.0.1'/>
      <image compression='off'/>
    </graphics>
    <sound model='ich9'>
      <audio id='1'/>
    </sound>
    <audio id='1' type='spice'/>
    <shmem name='looking-glass'>
      <model type='ivshmem-plain'/>
      <size unit='M'>{SHARED_MIB}</size>
    </shmem>"
            );
        }
        Screen::Monitor => {
            for input in &spec.inputs {
                let grab = if input.keyboard {
                    " grab='all' grabToggle='ctrl-ctrl' repeat='on'"
                } else {
                    ""
                };
                let _ = write!(
                    devices,
                    "
    <input type='evdev'>
      <source dev='{}'{grab}/>
    </input>",
                    escape(&input.path)
                );
            }
        }
    }
}

/// `0000:01:00.1` as a definition's four hex fields.
fn split(address: &str) -> Option<(&str, &str, &str, &str)> {
    let (domain, rest) = address.split_once(':')?;
    let (bus, rest) = rest.split_once(':')?;
    let (slot, function) = rest.split_once('.')?;
    Some((domain, bus, slot, function))
}

/// Text for an XML attribute.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
