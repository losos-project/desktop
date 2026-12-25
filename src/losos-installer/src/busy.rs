//! Letting go of a disk that is about to be erased: what still uses it, and
//! the partitions the kernel knows on it.
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use crate::install::{Event, command};

/// Lets go of `disks` and checks that nothing has a hold of one or of a
/// partition on it any more. Nothing is written, so an install asks this of
/// every disk before it erases the first. All are released before any is
/// checked: a file system over several is mounted from just one of them.
pub(crate) fn let_go(disks: &[PathBuf], events: &Sender<Event>) -> Result<(), String> {
    for disk in disks {
        release_disk(&disk.to_string_lossy(), events);
    }
    disks
        .iter()
        .try_for_each(|disk| claim(&disk.to_string_lossy(), events))
}

/// Fails when `disk` is in use, and has the kernel forget its partitions.
///
/// Having the kernel reread the table would check that as well, but udev then
/// sees the partitions anew, and LVM starts the volume groups on them again.
/// `udevadm lock` has udev do so too, for it opens the disk for writing.
fn claim(disk: &str, events: &Sender<Event>) -> Result<(), String> {
    // O_EXCL, which on a block device is a claim to all of it.
    let claim = OpenOptions::new().read(true).custom_flags(0o200).open(disk);
    claim.map_err(|e| match e.kind() {
        ErrorKind::ResourceBusy => in_use(disk, "something else holds it"),
        _ => format!("{disk}: {e}"),
    })?;
    // That does not see a partition someone only reads, which the kernel
    // does not let go of either.
    let forget = [
        "--timeout",
        "60",
        disk,
        "partx",
        "--delete",
        "--nr",
        "1:256",
        disk,
    ];
    command("flock", &forget, false, events).map_err(|e| in_use(disk, &e))?;
    Ok(())
}

fn in_use(disk: &str, why: &str) -> String {
    format!("{disk} has a partition in use, so it cannot be erased: {why}")
}

/// Runs `program` with udev kept off `disk` and its partitions, which it
/// opens to look at them whenever something wrote there.
pub(crate) fn locked(disk: &str, program: &[&str], events: &Sender<Event>) -> Result<(), String> {
    let device = format!("--device={disk}");
    let mut args = vec!["lock", &device, "--timeout=60"];
    args.extend(program);
    command("udevadm", &args, false, events).map(|_| ())
}

/// Erases `disk`'s partition table and has the kernel drop the partitions it
/// knew from it, before repart writes the new one.
///
/// repart formats the ESP through a partition device it adds to the kernel
/// itself, and that fails with "Failed to create new partition '/dev/vda2':
/// Device or resource busy" whenever the kernel still has a partition 2 from
/// the table that was there: any disk with a table on it, not only one left
/// by a failed install.
///
/// udev opens the partitions to look at them when the table changes, and the
/// kernel rereads no table while one is open. Its lock keeps udev off them.
pub(crate) fn forget_partitions(disk: &str, events: &Sender<Event>) -> Result<(), String> {
    let_go(&[disk.into()], events)?;
    command("wipefs", &["--all", "--force", disk], false, events)?;
    locked(disk, &["blockdev", "--rereadpt", disk], events).map_err(|e| in_use(disk, &e))?;
    command("udevadm", &["settle"], false, events)?;
    Ok(())
}

/// Unmounts, swaps off, deactivates volume groups and closes LUKS devices on
/// `disk` and its partitions, so repart can wipe its partition table. What
/// uses them is an OS someone opened from the live system, or an install that
/// was cut off with its ESP or download still mounted.
fn release_disk(disk: &str, events: &Sender<Event>) {
    let _ = events.send(Event::Line(format!(
        "Releasing anything still using {disk}."
    )));
    let columns = "PATH,MOUNTPOINTS";
    let listing = command("lsblk", &["-rn", "-o", columns, disk], true, events).unwrap_or_default();
    let mut nodes = Vec::new();
    for line in listing.lines() {
        let (node, mounts) = line.split_once(' ').unwrap_or((line, ""));
        nodes.push(node);
        // lsblk writes the line break between two mount points as this.
        let mounts: Vec<&str> = mounts.split("\\x0a").filter(|m| !m.is_empty()).collect();
        if mounts.contains(&"[SWAP]") {
            let _ = command("swapoff", &[node], false, events);
        } else if !mounts.is_empty() && !mounts.contains(&"/") && !mounts.contains(&"/iso") {
            let _ = command("umount", &["-R", "-A", node], false, events);
        }
    }
    if let Ok(pvs) = command(
        "pvs",
        &["--noheadings", "-o", "vg_name,pv_name"],
        true,
        events,
    ) {
        for vg in vgs_on(&pvs, &nodes) {
            let _ = command("vgchange", &["-an", &vg], false, events);
        }
    }
    // LVM-on-LUKS leaves crypt mappers after the volume group is gone; close
    // whatever still sits on a partition of this disk, deepest stacks first.
    for _ in 0..8 {
        let Ok(nodes) = command("lsblk", &["-rn", "-o", "PATH,TYPE", disk], true, events) else {
            break;
        };
        let names: Vec<String> = nodes
            .lines()
            .filter_map(|line| {
                let mut fields = line.split_whitespace();
                let path = fields.next()?;
                let kind = fields.next()?;
                (kind == "crypt").then(|| cryptsetup_name(path))
            })
            .collect();
        if names.is_empty() {
            break;
        }
        for name in names {
            let _ = command("cryptsetup", &["close", &name], false, events);
        }
    }
    let _ = command("udevadm", &["settle"], false, events);
}

fn cryptsetup_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// The volume groups with a physical volume among `nodes`, a disk's
/// partitions and what is mapped over them, from what `pvs` lists.
pub fn vgs_on(pvs_listing: &str, nodes: &[&str]) -> Vec<String> {
    let groups: BTreeSet<&str> = pvs_listing
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let group = fields.next()?;
            nodes.contains(&fields.next()?).then_some(group)
        })
        .collect();
    groups.into_iter().map(str::to_owned).collect()
}
