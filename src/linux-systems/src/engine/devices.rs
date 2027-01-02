//! What QEMU is told.

use std::{fs, fs::File, num::NonZero, path::PathBuf, thread};

use crate::{places::Places, power::Power, system::System};

/// A machine's parts. Each PCI device has a place of its own, as the systems
/// name their network after it.
pub struct Devices<'a> {
    system: System,
    places: &'a Places,
}

impl<'a> Devices<'a> {
    pub const fn of(system: System, places: &'a Places) -> Self {
        Self { system, places }
    }

    /// Where vhost-device-vsock meets QEMU.
    pub fn vsock(&self) -> PathBuf {
        self.places.runtime().join("vsock-device")
    }

    /// Where virtiofsd does.
    pub fn store(&self) -> PathBuf {
        self.places.runtime().join("store-device")
    }

    pub fn arguments(&self) -> Vec<String> {
        let memory = Self::memory(&fs::read_to_string("/proc/meminfo").unwrap_or_default());
        let processors = Self::processors(thread::available_parallelism().map_or(1, NonZero::get));
        // Without KVM it is emulated, slowly. With it, the machine says how
        // the memory it shares with the card is cached. An Intel processor
        // would else cache all of it, and the card would draw old data.
        let kvm = File::options().read(true).write(true).open("/dev/kvm");
        let processor = if kvm.is_ok() {
            ["kvm,honor-guest-pat=auto", "host"]
        } else {
            ["tcg", "max"]
        };
        let mut arguments = [
            format!("-name {}", self.system.name()),
            "-nodefaults -no-user-config -vga none".to_owned(),
            "-machine q35,memory-backend=memory".to_owned(),
            format!("-accel {} -cpu {}", processor[0], processor[1]),
            format!("-m {memory} -smp {processors}"),
            // The helpers read and write packets in the machine's memory.
            format!("-object memory-backend-memfd,id=memory,size={memory}M,share=on"),
            // What it no longer needs goes back to this PC.
            "-device virtio-balloon-pci,free-page-reporting=on,addr=0x8".to_owned(),
            "-device virtio-rng-pci,addr=0x9".to_owned(),
            "-device virtio-net-pci,netdev=net,mac=52:54:00:4c:4f:53,addr=0x10".to_owned(),
            Self::network(),
            // Its messages as it starts go to the unit's journal.
            "-chardev stdio,id=console,signal=off -serial chardev:console".to_owned(),
        ]
        .iter()
        .flat_map(|words| words.split(' ').map(str::to_owned).collect::<Vec<_>>())
        .collect::<Vec<_>>();
        arguments.extend(self.files());
        arguments.extend(Self::time_zone());
        arguments
    }

    /// Whatever has a path in it, which may have a space or a comma. The seed
    /// is a disk like the machine's own: Ubuntu Minimal looks for it before it
    /// has a driver for CD drives.
    fn files(&self) -> [String; 18] {
        let path = |path: PathBuf| path.to_string_lossy().replace(',', ",,");
        let seeds = PathBuf::from(std::env::var_os("LINUX_SYSTEMS_SEEDS").unwrap_or_default());
        let seed = seeds.join(format!("{}.iso", self.system.key()));
        [
            "-drive".to_owned(),
            format!(
                "if=none,id=disk,format=qcow2,discard=unmap,detect-zeroes=unmap,file={}",
                path(self.places.disk())
            ),
            "-device".to_owned(),
            "virtio-blk-pci,drive=disk,bootindex=1,addr=0x4".to_owned(),
            "-drive".to_owned(),
            format!("if=none,id=seed,format=raw,readonly=on,file={}", path(seed)),
            "-device".to_owned(),
            "virtio-blk-pci,drive=seed,addr=0x7".to_owned(),
            "-chardev".to_owned(),
            format!("socket,id=vsock,path={}", path(self.vsock())),
            "-device".to_owned(),
            "vhost-user-vsock-pci,chardev=vsock,addr=0x5".to_owned(),
            "-chardev".to_owned(),
            format!("socket,id=store,path={}", path(self.store())),
            "-device".to_owned(),
            "vhost-user-fs-pci,chardev=store,tag=store,addr=0x6".to_owned(),
            "-qmp".to_owned(),
            format!(
                "unix:{},server=on,wait=off",
                path(Power::control(self.places))
            ),
        ]
    }

    /// passt rather than QEMU's `user`, whose guests reach every service on
    /// this PC's 127.0.0.1. The one thing let through to this PC is DNS: DHCP
    /// names 10.0.2.3, and passt forwards those queries to resolved.
    fn network() -> String {
        [
            "-netdev passt,id=net,address=10.0.2.15,netmask=255.255.255.0,gateway=10.0.2.2",
            "mtu=1500,map-host-loopback=none",
            "dns=10.0.2.3,dns-forward=10.0.2.3,dns-host=127.0.0.53",
        ]
        .join(",")
    }

    /// Half of this PC's memory in megabytes, from 2 GB to 8 GB.
    fn memory(meminfo: &str) -> u64 {
        let total = meminfo.lines().find_map(|line| {
            let kilobytes = line.strip_prefix("MemTotal:")?.trim().strip_suffix("kB")?;
            kilobytes.trim().parse::<u64>().ok()
        });
        (total.unwrap_or_default() / 1024 / 2).clamp(2048, 8192)
    }

    /// Half of its processors, from two to eight.
    const fn processors(all: usize) -> usize {
        match all / 2 {
            0..=2 => 2,
            half @ 3..=7 => half,
            _ => 8,
        }
    }

    /// This PC's time zone, which the machine reads as it starts.
    fn time_zone() -> Vec<String> {
        let link = fs::read_link("/etc/localtime").unwrap_or_default();
        Self::zone(&link.to_string_lossy()).map_or_else(Vec::new, |zone| {
            let argument = format!("name=opt/losos/timezone,string={zone}");
            vec!["-fw_cfg".to_owned(), argument]
        })
    }

    fn zone(link: &str) -> Option<&str> {
        let (_, zone) = link.split_once("zoneinfo/")?;
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"/_+-".contains(&byte);
        zone.bytes().all(plain).then_some(zone)
    }
}

#[cfg(test)]
mod tests;
