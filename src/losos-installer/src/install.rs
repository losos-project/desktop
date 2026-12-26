//! The install itself: systemd-repart lays out the disk, systemd-sysupdate
//! fills it.
//!
//! repart creates the ESP, with Limine copied in, and
//! both slots' /usr partitions, empty and labelled `_empty`. That label is
//! what sysupdate looks for when it needs a partition to write a version
//! into, so the install that follows is an ordinary update: sysupdate reads
//! SHA256SUMS from the channel, downloads the newest UKI and both /usr halves,
//! writes the halves into one slot, relabels them with the version, and puts
//! the UKI on the ESP. Everything else -- root, /home, swap -- the installer
//! makes once the download is done, with Flathub's catalogue in root
//! ([`crate::catalogue`]), root encrypted when the person asked for a PIN
//! ([`crate::encrypt`]). With none of these, the installed system's first
//! boot makes them, as it does for an image written with dd.
//!
//! Online, the installer pulls the release artifact for the ISO's version
//! directly from GHCR with oras. The artifact carries the signed manifest and
//! its files; the installer verifies them and lets sysupdate read the selected
//! files from a scratch partition on the target disk. If the ISO's version
//! has no artifact (for example, a branch build), it pulls the channel's
//! current artifact instead. No hosted proxy or GitHub release-asset download
//! is needed.
//!
//! With a release disk attached, the same transfers read from it instead,
//! served from 127.0.0.1 like every other source ([`crate::github::Mirror`]),
//! since sysupdate only verifies what it downloads. The disk is checked against its
//! signed SHA256SUMS here first too, to say plainly what is wrong with it;
//! sysupdate's own check, on the bytes it writes, is the one that counts.
//! That is how an install works where the channel cannot be reached, such as a
//! VM whose network re-signs TLS with a certificate authority the installer
//! does not know.
//!
//! sysupdate's partition targets name the disk they write to, which the OS
//! cannot know when it writes the transfers, so they say [`TARGET`] and are
//! rendered for the chosen disk here. The UKI's target is the ESP's mount
//! point, which the OS does know, because it passes the same path to this
//! program.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::busy::{forget_partitions, let_go};
use crate::catalogue::Catalogue;
use crate::encrypt;

mod archive;
mod channel;
mod command;
mod confirm;
mod download;
mod events;
mod ghcr;
mod plan;
mod transfers;
mod verify;

pub(crate) use command::{command, wait_for};
pub use events::{Event, Step, explain_failure};
pub use plan::{GitHub, Pin, Plan};
pub use transfers::{Source, TARGET, render_transfers};
pub use verify::{has_release, parse_sums, verify_release};

use confirm::confirm_source;
use download::download;

/// Runs the whole install, reporting as it goes. Always ends with
/// [`Event::Finished`].
pub fn run(plan: &Plan, events: &Sender<Event>) {
    let result = install(plan, events);
    let _ = events.send(Event::Finished(result));
}

fn install(plan: &Plan, events: &Sender<Event>) -> Result<(), String> {
    let step = |s| {
        let _ = events.send(Event::Step(s));
    };

    // Before the wipe. A refused update server must not leave a new
    // partition table and an empty boot partition behind.
    confirm_source(plan, events)?;

    step(Step::Partition);
    let disk = plan.disks.system.path.to_string_lossy().into_owned();
    // Every disk before the first is erased, so that one that is in use, or
    // is another disk by now, leaves them all as they were.
    plan.disks.unchanged(Path::new("/sys"))?;
    // What an installer that crashed left has the disk's new /usr mounted.
    Catalogue::clear(&plan.work, events);
    let_go(&plan.disks.nodes(), events)?;
    forget_partitions(&disk, events)?;
    let definitions = format!("--definitions={}", plan.repart_definitions.display());
    // --empty=force writes a fresh partition table whatever was there; the
    // person typed `erase` to get here. A random seed, because repart derives
    // the partitions' UUIDs from the machine ID otherwise, which a VM's live
    // system has the same every time, and other disks are tied to this
    // install by the ESP's (losos-home-disks).
    let table = command(
        "systemd-repart",
        &[
            "--dry-run=no",
            "--empty=force",
            "--seed=random",
            &definitions,
            "--json=short",
            &disk,
        ],
        true,
        events,
    )?;
    let esp = esp_node(&table)?;
    if let Some(spread) = &plan.spread {
        spread.erase(&table, &plan.work, events)?;
    }

    step(Step::Mount);
    // The kernel has the new table; udev still has to make the node.
    command("udevadm", &["settle"], false, events)?;
    wait_for(&esp, Duration::from_secs(10))?;
    fs::create_dir_all(&plan.esp).map_err(|e| format!("{}: {e}", plan.esp.display()))?;
    let esp_text = esp.to_string_lossy().into_owned();
    let mount_point = plan.esp.to_string_lossy().into_owned();
    command(
        "mount",
        &["-t", "vfat", "-o", "umask=0077", &esp_text, &mount_point],
        false,
        events,
    )?;

    step(Step::Download);
    let downloaded = download(plan, &disk, events);
    // Unmount even when the download failed, so the next attempt can
    // repartition the disk.
    let unmounted = command("umount", &[&mount_point], false, events).map(|_| ());
    match (downloaded, unmounted) {
        (Ok(()), Ok(())) => {}
        (Err(download), Ok(())) => return Err(explain_failure(&download, false)),
        (Ok(()), Err(unmount)) => return Err(unmount),
        (Err(download), Err(unmount)) => {
            return Err(format!(
                "{}; cleanup also failed: {unmount}",
                explain_failure(&download, false)
            ));
        }
    }
    // Only once the ESP is unmounted. The menu program reads and writes the
    // FAT with mtools on the whole-disk device. While the vfat is mounted,
    // the UKIs sysupdate wrote through the mount are still only in the
    // kernel's cache, so mtools found an empty EFI/Linux, wrote a menu with
    // no entries, and the unmount then flushed over its writes. Limine
    // showed "config file contains no valid entries" on the installed disk.
    if let Some(program) = &plan.bios_boot {
        let program = program.to_string_lossy().into_owned();
        command(&program, &[disk.as_str()], false, events)?;
    }
    // From here on, after the download, whose scratch partition is in the
    // space root, /home and swap are about to take, and is gone by now.
    if let Some(catalogue) = &plan.catalogue {
        step(Step::Catalogue);
        let alone = plan.encrypt.is_none() && plan.spread.is_none();
        catalogue.seed(&disk, &plan.work, alone, events);
    }
    if let Some((layout, pin)) = &plan.encrypt {
        step(Step::Encrypt);
        let key = encrypt::run(layout, &disk, &plan.work, &pin.0, events)?;
        let _ = events.send(Event::RecoveryKey(key));
    }
    if let Some(spread) = &plan.spread {
        step(Step::Spread);
        spread.join(&disk, &table, &plan.work, plan.encrypt.is_none(), events)?;
    }
    step(Step::Finish);
    Catalogue::clear(&plan.work, events);
    command("sync", &[], false, events)?;
    Ok(())
}

/// The ESP's device node, from repart's JSON summary of the table it wrote.
///
/// # Errors
/// When it is not JSON, or has no ESP.
pub fn esp_node(json: &str) -> Result<PathBuf, String> {
    let table: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("systemd-repart's output: {e}"))?;
    table
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["type"] == "esp")
        .and_then(|p| p["node"].as_str())
        .map(PathBuf::from)
        .ok_or_else(|| "systemd-repart reported no ESP".to_owned())
}
