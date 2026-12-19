//! The install itself: systemd-repart lays out the disk, systemd-sysupdate
//! fills it.
//!
//! repart creates the ESP, with Limine copied in, and
//! both slots' /usr partitions, empty and labelled `_empty`. That label is
//! what sysupdate looks for when it needs a partition to write a version
//! into, so the install that follows is an ordinary update: sysupdate reads
//! SHA256SUMS from the channel, downloads the newest UKI and both /usr halves,
//! writes the halves into one slot, relabels them with the version, and puts
//! the UKI on the ESP. Everything else -- root, /home, swap -- is made by the
//! installed system's first boot, as it is for an image written with dd,
//! unless the person asked for a PIN at startup: then the installer makes
//! them itself once the download is done, root encrypted
//! ([`crate::encrypt`]).
//!
//! Online, the installer pulls the release artifact for the ISO's version
//! directly from GHCR with oras. The artifact carries the signed manifest and
//! its files; the installer verifies them and lets sysupdate read the selected
//! files from a scratch partition on the target disk. If the ISO's version
//! has no artifact (for example, a branch build), it pulls the channel's
//! current artifact instead. No hosted proxy or GitHub release-asset download
//! is needed.
//!
//! With a release disk attached, the same transfers read from it instead: their sources become local files, and the files are checked
//! against the release's signed SHA256SUMS here first, since sysupdate only
//! verifies signatures on what it downloads. That is how an install works
//! where the channel cannot be reached, such as a VM whose network
//! re-signs TLS with a certificate authority the installer does not know.
//!
//! sysupdate's partition targets name the disk they write to, which the OS
//! cannot know when it writes the transfers, so they say [`TARGET`] and are
//! rendered for the chosen disk here. The UKI's target is the ESP's mount
//! point, which the OS does know, because it passes the same path to this
//! program.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use crate::encrypt;
use crate::github;
use crate::stage::{self, Scratch};

/// Stands for the target disk's device node in the transfer templates.
pub const TARGET: &str = "@TARGET@";

/// The OCI layer used to install an ISO's initial version in one download.
const INITIAL_UPDATE_ARCHIVE: &str = "initial-update.tar.xz";

#[derive(Debug, Clone)]
pub struct Plan {
    pub disk: PathBuf,
    pub repart_definitions: PathBuf,
    pub sysupdate_templates: PathBuf,
    pub esp: PathBuf,
    pub work: PathBuf,
    /// The channel's URL, as the transfers' sources name it.
    pub source: Option<String>,
    /// The channel's index on the documentation site, when the OS updates
    /// from GitHub Releases through it (update-source.nix): which release
    /// assets make up each file, so the installer can fetch them itself.
    pub index: Option<String>,
    /// The GitHub release to install from, when the ISO knows its own.
    pub release: Option<GitHub>,
    /// A directory holding a release (its SHA256SUMS, SHA256SUMS.gpg and the
    /// files they list), used in place of the channel when [`has_release`]
    /// says one is there.
    pub local: Option<PathBuf>,
    /// A program that makes the disk start on a legacy BIOS PC, run with
    /// the disk as its argument once the system is on it. The OS passes
    /// its Limine installer here on x86_64 (bios.nix); UEFI firmware ignores
    /// what it writes.
    pub bios_boot: Option<PathBuf>,
    /// Root encrypted with this PIN, laid out as this says, when the person
    /// asked for a PIN at startup.
    pub encrypt: Option<(encrypt::Layout, Pin)>,
}

/// A PIN, kept out of every `{:?}` a plan is printed with.
#[derive(Clone, PartialEq, Eq)]
pub struct Pin(pub String);

impl std::fmt::Debug for Pin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pin(…)")
    }
}

impl Plan {
    /// The steps this install takes, in order.
    pub fn steps(&self) -> Vec<Step> {
        Step::ALL
            .into_iter()
            .filter(|s| *s != Step::Encrypt || self.encrypt.is_some())
            .collect()
    }
}

/// Which GitHub release an online install reads ([`crate::github`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHub {
    /// `owner/name`.
    pub repo: String,
    /// The cadence the ISO was built for, `losos.channel`.
    pub channel: String,
    /// The version the ISO was built as, `losos.version`.
    pub version: String,
    /// The architecture's name in release file names.
    pub arch: String,
}

/// Where the release signing key is, as sysupdate itself reads it.
const PUBRING: &str = "/etc/systemd/import-pubring.pgp";

/// Whether `dir` holds a release to install from.
pub fn has_release(dir: &Path) -> bool {
    dir.join("SHA256SUMS").is_file()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Partition,
    Mount,
    Download,
    Encrypt,
    Finish,
}

impl Step {
    /// Every step there is; [`Plan::steps`] says which an install takes.
    pub const ALL: [Step; 5] = [
        Step::Partition,
        Step::Mount,
        Step::Download,
        Step::Encrypt,
        Step::Finish,
    ];

    /// What the installer's page says while this step runs.
    pub fn title(self) -> &'static str {
        match self {
            Step::Partition => "Partitioning the disk",
            Step::Mount => "Mounting the new boot partition",
            Step::Download => "Downloading and writing the system",
            Step::Encrypt => "Encrypting the system's data",
            Step::Finish => "Finishing",
        }
    }
}

#[derive(Debug)]
pub enum Event {
    Step(Step),
    Line(String),
    /// Root's recovery key, to show the person once and never log.
    RecoveryKey(String),
    Finished(Result<(), String>),
}

/// Runs the whole install, reporting as it goes. Always ends with
/// [`Event::Finished`].
pub fn run(plan: &Plan, events: &Sender<Event>) {
    let result = install(plan, events);
    let _ = events.send(Event::Finished(result));
}

/// What the failure page should say. Tool names and HTTP statuses stay in
/// the log underneath; the sentence on the page is the one a person acts on.
///
/// `disk_untouched` is true only when the failure happened before the
/// partition table was wiped.
pub fn explain_failure(raw: &str, disk_untouched: bool) -> String {
    if raw.starts_with("The update server") || raw.starts_with("The system was not written") {
        return raw.to_owned();
    }
    let network = raw.contains("oras failed")
        || raw.contains("curl failed")
        || raw.contains("aria2")
        || raw.contains("systemd-sysupdate")
        || raw.contains("402")
        || raw.contains("registry has no image");
    if !network {
        return raw.to_owned();
    }
    if disk_untouched {
        "The update server could not be reached or refused the download, so nothing on the disk was changed. Check the network and try again.".into()
    } else {
        "The system was not written. The disk was partitioned, and the download then failed. Check the network and try again.".into()
    }
}

/// The versioned GHCR artifact for this ISO, and the channel's moving tag.
fn ghcr_refs(release: &GitHub) -> (String, String) {
    (
        format!(
            "ghcr.io/{}/images:{}-{}-{}",
            release.repo, release.channel, release.version, release.arch
        ),
        format!(
            "ghcr.io/{}/images:{}-{}",
            release.repo, release.channel, release.arch
        ),
    )
}

/// Confirms a release can be read before the disk is erased.
///
/// A missing registry image falls through to the channel index. When every
/// source refuses, the install stops here and the partition table is left
/// as it was.
fn confirm_source(plan: &Plan, events: &Sender<Event>) -> Result<(), String> {
    if plan.local.as_ref().is_some_and(|dir| has_release(dir)) {
        return Ok(());
    }
    let mut registry_missed = false;
    if let Some(release) = &plan.release {
        let (image, current) = ghcr_refs(release);
        let found = match github::release_tag(&release.channel, &release.version) {
            Some(_) => {
                oci_manifest(&image, events).is_ok() || oci_manifest(&current, events).is_ok()
            }
            None => oci_manifest(&current, events).is_ok(),
        };
        if found {
            return Ok(());
        }
        registry_missed = true;
        let _ = events.send(Event::Line(
            "No release image could be read from the registry. Checking the update index.".into(),
        ));
    }
    if let Some(index) = &plan.index {
        return probe_https(index, events);
    }
    if let Some(source) = &plan.source {
        let base = source.trim_end_matches('/');
        return probe_https(&format!("{base}/SHA256SUMS"), events);
    }
    if registry_missed {
        return Err(explain_failure(
            "the registry has no image for this installer",
            true,
        ));
    }
    Ok(())
}

/// Fetches `url` and fails without printing its body. Used to learn that an
/// update server will answer before anything on the disk is changed.
fn probe_https(url: &str, events: &Sender<Event>) -> Result<(), String> {
    command(
        "curl",
        &[
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--retry",
            "3",
            "--output",
            "/dev/null",
            url,
        ],
        true,
        events,
    )
    .map(|_| ())
    .map_err(|e| explain_failure(&e, true))
}

fn install(plan: &Plan, events: &Sender<Event>) -> Result<(), String> {
    let step = |s| {
        let _ = events.send(Event::Step(s));
    };

    // Before the wipe. A refused update server must not leave a new
    // partition table and an empty boot partition behind.
    confirm_source(plan, events)?;

    step(Step::Partition);
    let disk = plan.disk.to_string_lossy().into_owned();
    forget_partitions(&disk, events)?;
    let definitions = format!("--definitions={}", plan.repart_definitions.display());
    // --empty=force writes a fresh partition table whatever was there; the
    // person typed `erase` to get here.
    let table = command(
        "systemd-repart",
        &[
            "--dry-run=no",
            "--empty=force",
            &definitions,
            "--json=short",
            &disk,
        ],
        true,
        events,
    )?;
    let esp = esp_node(&table)?;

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
    // After the download, whose scratch partition is in the space root,
    // /home and swap are about to take, and is gone by now.
    if let Some((layout, pin)) = &plan.encrypt {
        step(Step::Encrypt);
        let key = encrypt::run(layout, &disk, &plan.work, &pin.0, events)?;
        let _ = events.send(Event::RecoveryKey(key));
    }
    step(Step::Finish);
    command("sync", &[], false, events)?;
    Ok(())
}

/// Erases `disk`'s partition table and has the kernel drop the partitions it
/// knew from it, before repart writes the new one.
///
/// repart formats the ESP through a partition device it adds to the kernel
/// itself, and that fails with "Failed to create new partition '/dev/vda2':
/// Device or resource busy" whenever the kernel still has a partition 2 from
/// the table that was there: any disk with a table on it, not only one left
/// by a failed install. Asking the kernel to reread the table first also
/// stops an install, before anything is written, when a partition on the
/// disk is mounted or otherwise open, since the kernel then refuses.
fn forget_partitions(disk: &str, events: &Sender<Event>) -> Result<(), String> {
    release_disk(disk, events);
    let in_use = |e: String| format!("{disk} has a partition in use, so it cannot be erased: {e}");
    command("blockdev", &["--rereadpt", disk], false, events).map_err(in_use)?;
    command("wipefs", &["--all", "--force", disk], false, events)?;
    command("blockdev", &["--rereadpt", disk], false, events).map_err(in_use)?;
    command("udevadm", &["settle"], false, events)?;
    Ok(())
}

/// Unmounts, swaps off, deactivates volume groups and closes LUKS devices on
/// `disk` so repart can wipe its partition table. A machine that still runs
/// another OS from LVM-on-LUKS on that disk often needs this before
/// `blockdev --rereadpt` succeeds; nothing here was done before, so people
/// fixed it by hand from tty2 with `vgchange -an` and `cryptsetup close`.
fn release_disk(disk: &str, events: &Sender<Event>) {
    let _ = events.send(Event::Line(format!(
        "Releasing anything still using {disk}."
    )));
    if let Ok(targets) = command(
        "findmnt",
        &["-rn", "-S", disk, "-o", "TARGET"],
        true,
        events,
    ) {
        let mut mounts: Vec<&str> = targets.lines().filter(|line| !line.is_empty()).collect();
        mounts.sort_by_key(|target| std::cmp::Reverse(target.len()));
        for target in mounts {
            if target == "/" || target == "/iso" {
                continue;
            }
            if target.starts_with("/run/losos-installer") {
                continue;
            }
            let _ = command("umount", &["-R", target], false, events);
        }
    }
    if let Ok(swap) = command(
        "findmnt",
        &["-rn", "-S", disk, "-t", "swap", "-o", "SOURCE"],
        true,
        events,
    ) {
        for source in swap.lines().filter(|line| !line.is_empty()) {
            let _ = command("swapoff", &[source], false, events);
        }
    }
    if let Ok(pvs) = command(
        "pvs",
        &["--noheadings", "-o", "vg_name,pv_name"],
        true,
        events,
    ) {
        for vg in vgs_on_disk(&pvs, disk) {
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

pub fn vgs_on_disk(pvs_listing: &str, disk: &str) -> Vec<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    // A partition of the disk: `sda1`, or `nvme0n1p1` when the disk's own
    // name ends in a digit. `nvme0n10` is another disk.
    let partition = |pv: &str| {
        pv.strip_prefix(disk).is_some_and(|rest| {
            if disk.ends_with(|c: char| c.is_ascii_digit()) {
                rest.strip_prefix('p').is_some_and(digits)
            } else {
                digits(rest)
            }
        })
    };
    let mut vgs = BTreeSet::new();
    for line in pvs_listing.lines() {
        let mut fields = line.split_whitespace();
        let Some(vg) = fields.next() else {
            continue;
        };
        let Some(pv) = fields.next() else {
            continue;
        };
        if pv == disk || partition(pv) {
            vgs.insert(vg.to_owned());
        }
    }
    vgs.into_iter().collect()
}

fn download(plan: &Plan, disk: &str, events: &Sender<Event>) -> Result<(), String> {
    let linux = plan.esp.join("EFI/Linux");
    fs::create_dir_all(&linux).map_err(|e| format!("{}: {e}", linux.display()))?;
    let transfers = plan.work.join("sysupdate.d");
    match (&plan.source, &plan.local, &plan.release) {
        (Some(url), Some(dir), _) if has_release(dir) => {
            let _ = events.send(Event::Line(format!(
                "Installing from the release in {} instead of {url}",
                dir.display()
            )));
            verify_release(dir, Path::new(PUBRING), &plan.work, events)?;
            render_transfers(
                &plan.sysupdate_templates,
                &transfers,
                disk,
                Source::Disk(Local { url, dir }),
            )?;
            sysupdate(plan, events)?;
        }
        (Some(url), _, Some(release)) => {
            let (image, current) = ghcr_refs(release);
            let exact =
                github::release_tag(&release.channel, &release.version).map(|_| image.as_str());
            let (reference, manifest, version) = match exact {
                Some(reference) => match oci_manifest(reference, events) {
                    Ok(manifest) => (
                        reference.to_owned(),
                        manifest,
                        Some(release.version.as_str()),
                    ),
                    Err(e) => {
                        let _ = events.send(Event::Line(format!(
                            "No GHCR image for this ISO version ({e}); trying the current {} image",
                            release.channel
                        )));
                        match oci_manifest(&current, events) {
                            Ok(manifest) => (current.clone(), manifest, None),
                            Err(e2) => {
                                let _ = events.send(Event::Line(format!(
                                    "No registry image for this installer ({e2}); trying the update index"
                                )));
                                return channel(plan, disk, url, events);
                            }
                        }
                    }
                },
                None => {
                    let _ = events.send(Event::Line(format!(
                        "{} is not a published release version; pulling the current {} image",
                        release.version, release.channel
                    )));
                    match oci_manifest(&current, events) {
                        Ok(manifest) => (current.clone(), manifest, None),
                        Err(e) => {
                            let _ = events.send(Event::Line(format!(
                                "No registry image for this installer ({e}); trying the update index"
                            )));
                            return channel(plan, disk, url, events);
                        }
                    }
                }
            };
            let files = oci_files(&manifest, &release.arch)?;
            let _ = events.send(Event::Line(format!(
                "Installing directly from GHCR artifact {reference}"
            )));
            online_oci(plan, disk, url, &reference, &files, version, events)?;
        }
        (Some(url), _, None) => channel(plan, disk, url, events)?,
        _ => {
            render_transfers(&plan.sysupdate_templates, &transfers, disk, Source::Channel)?;
            sysupdate(plan, events)?;
        }
    }
    // sysupdate exits 0 saying "No update needed" when no version has a
    // source for every transfer, which is how a release missing a file looks
    // (a release disk without x86_64's BIOS halves). The install then ended
    // in "Installed" over an empty ESP and two empty slots.
    if !has_uki(&linux) {
        return Err(format!(
            "systemd-sysupdate installed nothing: no release there has every file its transfers need ({} is empty)",
            linux.display()
        ));
    }
    Ok(())
}

/// `systemd-sysupdate update` with the transfers rendered under `plan.work`.
fn sysupdate(plan: &Plan, events: &Sender<Event>) -> Result<(), String> {
    let definitions = format!("--definitions={}", plan.work.join("sysupdate.d").display());
    command(
        "systemd-sysupdate",
        &[&definitions, "update"],
        false,
        events,
    )
    .map(|_| ())
}

/// Fetches an OCI image manifest from GHCR. The artifact is public, so
/// oras can pull it without a token.
fn oci_manifest(reference: &str, events: &Sender<Event>) -> Result<serde_json::Value, String> {
    let text = command("oras", &["manifest", "fetch", reference], true, events)?;
    serde_json::from_str(&text).map_err(|e| format!("{reference}: invalid OCI manifest: {e}"))
}

/// Files in the release artifact, keyed by their original file names. ORAS
/// records each pushed file's name in the standard OCI title annotation.
fn oci_files(
    manifest: &serde_json::Value,
    arch: &str,
) -> Result<BTreeMap<String, github::File>, String> {
    let layers = manifest["layers"]
        .as_array()
        .ok_or_else(|| "GHCR image manifest has no layers".to_owned())?;
    let mut files = BTreeMap::new();
    for layer in layers {
        let name = layer["annotations"]["org.opencontainers.image.title"]
            .as_str()
            .ok_or_else(|| "GHCR image layer has no file-name annotation".to_owned())?;
        let path = Path::new(name);
        if path.components().count() != 1 || name == "." || name == ".." {
            return Err(format!("GHCR image contains an unsafe file name: {name}"));
        }
        let size = layer["size"]
            .as_u64()
            .ok_or_else(|| format!("GHCR image layer {name} has no size"))?;
        let logical_name = if name == format!("SHA256SUMS-{arch}") {
            "SHA256SUMS"
        } else if name == format!("SHA256SUMS-{arch}.gpg") {
            "SHA256SUMS.gpg"
        } else {
            name
        };
        files.insert(
            logical_name.to_owned(),
            github::File {
                // Store the OCI digest here; online_oci fetches each selected
                // layer directly, writing it under its sysupdate file name.
                urls: vec![
                    layer["digest"]
                        .as_str()
                        .ok_or_else(|| format!("GHCR image layer {name} has no digest"))?
                        .to_owned(),
                ],
                size,
            },
        );
    }
    Ok(files)
}

/// Pull only the files sysupdate needs from an OCI release artifact. The
/// selected layers are staged on the target disk, verified against the
/// release's signed SHA256SUMS, and served to sysupdate as local files.
fn online_oci(
    plan: &Plan,
    disk: &str,
    url: &str,
    reference: &str,
    files: &BTreeMap<String, github::File>,
    version: Option<&str>,
    events: &Sender<Event>,
) -> Result<(), String> {
    let patterns = stage::source_patterns(&plan.sysupdate_templates)?;
    let wanted = stage::wanted(files, &patterns, version)?;
    if let Some(archive) = files.get(INITIAL_UPDATE_ARCHIVE) {
        return online_oci_archive(plan, disk, url, reference, archive, &wanted, events);
    }
    let scratch = Scratch::create(disk, stage::scratch_size(&wanted), &plan.work, events)?;
    let installed = (|| {
        // A full `oras pull` would also download the ISO and disk image.
        // Fetch only the selected layer digests into their logical file names.
        let repository = reference
            .rsplit_once(':')
            .map(|(name, _)| name)
            .unwrap_or(reference);
        for (name, file) in &wanted {
            let digest = file
                .urls
                .first()
                .ok_or_else(|| format!("GHCR image layer {name} has no digest"))?;
            let output = scratch.mount.join(name).to_string_lossy().into_owned();
            let blob = format!("{repository}@{digest}");
            command(
                "oras",
                &["blob", "fetch", "--output", &output, &blob],
                false,
                events,
            )?;
        }
        verify_release(&scratch.mount, Path::new(PUBRING), &plan.work, events)?;
        render_transfers(
            &plan.sysupdate_templates,
            &plan.work.join("sysupdate.d"),
            disk,
            Source::Disk(Local {
                url,
                dir: &scratch.mount,
            }),
        )?;
        sysupdate(plan, events)
    })();
    let removed = scratch.remove(disk, events);
    match (installed, removed) {
        (Ok(()), removed) => removed,
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(cleanup)) => Err(format!("{e}; cleanup also failed: {cleanup}")),
    }
}

/// Installs the first version from the XZ archive carried by a release's OCI
/// artifact. The archive and all extracted files live on the target disk's
/// scratch partition, never in tmpfs. Payloads that are already XZ files
/// (the /usr and verity images) keep their existing compression; other update
/// files have an individual XZ layer inside the compressed tar archive.
fn online_oci_archive(
    plan: &Plan,
    disk: &str,
    url: &str,
    reference: &str,
    archive: &github::File,
    wanted: &BTreeMap<String, github::File>,
    events: &Sender<Event>,
) -> Result<(), String> {
    // Peak disk use is the downloaded archive plus its expanded members.
    // The archive is removed before individually compressed members expand.
    let scratch_bytes = initial_archive_scratch_size(wanted, archive.size);
    let scratch = Scratch::create(disk, scratch_bytes, &plan.work, events)?;
    let installed = (|| {
        let digest = archive
            .urls
            .first()
            .ok_or_else(|| "GHCR initial update archive has no digest".to_owned())?;
        let repository = reference
            .rsplit_once(':')
            .map(|(name, _)| name)
            .unwrap_or(reference);
        let blob = format!("{repository}@{digest}");
        let archive_path = scratch.mount.join(INITIAL_UPDATE_ARCHIVE);
        let archive_text = archive_path.to_string_lossy().into_owned();
        command(
            "oras",
            &["blob", "fetch", "--output", &archive_text, &blob],
            false,
            events,
        )?;
        let actual_size = fs::metadata(&archive_path)
            .map_err(|e| format!("{}: {e}", archive_path.display()))?
            .len();
        if actual_size != archive.size {
            return Err(format!(
                "initial update archive has {actual_size} bytes, expected {}",
                archive.size
            ));
        }

        // Verify that the archive contains exactly the regular-file members
        // expected from the signed manifest and transfer names before letting
        // tar extract anything. All members are flat file names, not paths.
        let listing = command(
            "bash",
            &[
                "-o",
                "pipefail",
                "-c",
                r#"xz -dc -- "$1" | tar -tvf -"#,
                "losos-initial-update",
                &archive_text,
            ],
            true,
            events,
        )?;
        let mut actual_members = Vec::new();
        for line in listing.lines().filter(|line| !line.trim().is_empty()) {
            let mut fields = line.split_whitespace();
            let kind = fields.next().unwrap_or_default();
            let member = fields.last().unwrap_or_default();
            let path = Path::new(member);
            if !kind.starts_with('-')
                || path.components().count() != 1
                || path.file_name().and_then(|name| name.to_str()) != Some(member)
            {
                return Err(format!("unsafe initial update archive member: {line}"));
            }
            actual_members.push(member.to_owned());
        }
        actual_members.sort();
        if actual_members.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("initial update archive contains duplicate members".to_owned());
        }
        let mut expected_members = vec!["SHA256SUMS".to_owned(), "SHA256SUMS.gpg".to_owned()];
        for name in wanted.keys() {
            if name == "SHA256SUMS" || name == "SHA256SUMS.gpg" {
                continue;
            }
            expected_members.push(if name.ends_with(".raw.xz") {
                name.clone()
            } else {
                format!("{name}.xz")
            });
        }
        expected_members.sort();
        if actual_members != expected_members {
            return Err(format!(
                "initial update archive members differ from the transfer set (expected {}, got {})",
                expected_members.len(),
                actual_members.len()
            ));
        }

        // Extract the validated archive onto the target's ext4 scratch
        // partition. The tar stream is piped from XZ, not buffered in RAM.
        let mount_text = scratch.mount.to_string_lossy().into_owned();
        command(
            "bash",
            &[
                "-o",
                "pipefail",
                "-c",
                r#"xz -dc -- "$1" | tar -xf - -C "$2""#,
                "losos-initial-update",
                &archive_text,
                &mount_text,
            ],
            false,
            events,
        )?;
        fs::remove_file(&archive_path).map_err(|e| format!("{}: {e}", archive_path.display()))?;

        // Unwrap the individually compressed files in place. /usr and verity
        // are already named *.raw.xz, so they retain the XZ data sysupdate
        // expects. All files remain on the scratch partition, not tmpfs.
        for (name, file) in wanted {
            if name == "SHA256SUMS" || name == "SHA256SUMS.gpg" {
                continue;
            }
            if !name.ends_with(".raw.xz") {
                let encoded = scratch.mount.join(format!("{name}.xz"));
                let encoded_text = encoded.to_string_lossy().into_owned();
                command("xz", &["--decompress", "--", &encoded_text], false, events)?;
            }
            let output = scratch.mount.join(name);
            let actual_size = fs::metadata(&output)
                .map_err(|e| format!("{}: {e}", output.display()))?
                .len();
            if actual_size != file.size {
                return Err(format!(
                    "{name}: archive extracted {actual_size} bytes, expected {}",
                    file.size
                ));
            }
        }

        // The original signed manifest hashes the restored payload names.
        // sysupdate then writes them into the selected empty slot.
        verify_release(&scratch.mount, Path::new(PUBRING), &plan.work, events)?;
        render_transfers(
            &plan.sysupdate_templates,
            &plan.work.join("sysupdate.d"),
            disk,
            Source::Disk(Local {
                url,
                dir: &scratch.mount,
            }),
        )?;
        sysupdate(plan, events)
    })();
    // The scratch partition (including every staged update file) is deleted
    // on both success and error, restoring the space needed on first boot.
    let removed = scratch.remove(disk, events);
    match (installed, removed) {
        (Ok(()), removed) => removed,
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(cleanup)) => Err(format!("{e}; cleanup also failed: {cleanup}")),
    }
}

/// Size for the archive plus the original-size files that will be extracted
/// beside it. Member payloads are expanded on disk only after the archive has
/// been deleted, so a second full compressed copy is never needed.
fn initial_archive_scratch_size(files: &BTreeMap<String, github::File>, archive_size: u64) -> u64 {
    const MIB: u64 = 1 << 20;
    let payload_bytes: u64 = files.values().map(|file| file.size).sum();
    let bytes = archive_size.saturating_add(payload_bytes);
    (bytes + bytes / 8 + 256 * MIB).div_ceil(MIB) * MIB
}

/// The channel's newest release: fetched with aria2 from the assets the
/// index names when there is one, and otherwise read by sysupdate from the
/// channel's URL itself, as an update reads it.
fn channel(plan: &Plan, disk: &str, url: &str, events: &Sender<Event>) -> Result<(), String> {
    let Some(index) = &plan.index else {
        let transfers = plan.work.join("sysupdate.d");
        render_transfers(&plan.sysupdate_templates, &transfers, disk, Source::Channel)?;
        return sysupdate(plan, events);
    };
    let text = command(
        "curl",
        &[
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--retry",
            "3",
            index,
        ],
        true,
        events,
    )?;
    online(plan, disk, url, &stage::index_files(&text), None, events)
}

/// Installs `files` (the release or the channel's index, by the names
/// sysupdate asks for), `version`'s or the newest: aria2 fetches what the
/// transfers read into a scratch partition on `disk`, and sysupdate reads it
/// from [`github::Mirror`] in place of the channel at `url`.
fn online(
    plan: &Plan,
    disk: &str,
    url: &str,
    files: &BTreeMap<String, github::File>,
    version: Option<&str>,
    events: &Sender<Event>,
) -> Result<(), String> {
    let patterns = stage::source_patterns(&plan.sysupdate_templates)?;
    let wanted = stage::wanted(files, &patterns, version)?;
    let scratch = Scratch::create(disk, stage::scratch_size(&wanted), &plan.work, events)?;
    let installed = (|| {
        let staged = stage::fetch(&wanted, &scratch.mount, &plan.work, events)?;
        let mirror = github::Mirror::new(staged)
            .map_err(|e| format!("serving the release to sysupdate: {e}"))?;
        let local = mirror.url().map_err(|e| format!("{e}"))?;
        render_transfers(
            &plan.sysupdate_templates,
            &plan.work.join("sysupdate.d"),
            disk,
            Source::Mirror {
                url,
                mirror: &local,
            },
        )?;
        mirror.serve(events, || sysupdate(plan, events))
    })();
    // Removed even when the install failed, though the next attempt erases
    // the disk anyway, so a disk left as it is has no scratch partition in
    // the space first boot gives root.
    let removed = scratch.remove(disk, events);
    match (installed, removed) {
        (Ok(()), removed) => removed,
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(cleanup)) => Err(format!("{e}; cleanup also failed: {cleanup}")),
    }
}

/// Whether `dir` holds a UKI, without which the installed disk has nothing
/// to boot.
fn has_uki(dir: &Path) -> bool {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.path().extension().is_some_and(|ext| ext == "efi"))
}

/// The ESP's device node, from repart's JSON summary of the table it wrote.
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

/// A release directory standing in for the channel at `url`.
#[derive(Debug, Clone, Copy)]
pub struct Local<'a> {
    pub url: &'a str,
    pub dir: &'a Path,
}

/// Where the rendered transfers read from.
#[derive(Debug, Clone, Copy)]
pub enum Source<'a> {
    /// The channel, as the OS wrote them.
    Channel,
    /// A release disk's directory.
    Disk(Local<'a>),
    /// The channel's files at another URL, the release served by
    /// [`crate::github::Mirror`].
    Mirror { url: &'a str, mirror: &'a str },
}

/// Copies every transfer in `templates` into `out`, naming `disk` as the
/// partition target, and reading from `source`.
pub fn render_transfers(
    templates: &Path,
    out: &Path,
    disk: &str,
    source: Source,
) -> Result<(), String> {
    let fail = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    if out.exists() {
        fs::remove_dir_all(out).map_err(|e| fail(out, e))?;
    }
    fs::create_dir_all(out).map_err(|e| fail(out, e))?;
    let mut entries: Vec<_> = fs::read_dir(templates)
        .map_err(|e| fail(templates, e))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "transfer"))
        .collect();
    entries.sort();
    if entries.is_empty() {
        return Err(format!("{}: no transfers", templates.display()));
    }
    for template in entries {
        let text = fs::read_to_string(&template).map_err(|e| fail(&template, e))?;
        let text = match source {
            Source::Channel => text,
            Source::Disk(local) => localise(&text, local),
            Source::Mirror { url, mirror } => relocate(&text, url, mirror),
        };
        let target = out.join(template.file_name().unwrap_or_default());
        fs::write(&target, text.replace(TARGET, disk)).map_err(|e| fail(&target, e))?;
    }
    Ok(())
}

/// A transfer whose source is the channel, turned into one whose source is
/// the same files in a directory. Only the source's own two lines change:
/// the patterns stay, so sysupdate picks the newest version there exactly as
/// it would from the channel, and `Verify=` stays too, though sysupdate only
/// acts on it for downloads ([`verify_release`] stands in for it).
fn localise(text: &str, local: Local) -> String {
    let path = format!("Path={}", local.url);
    text.lines()
        .map(|line| match line.trim() {
            "Type=url-file" => "Type=regular-file".to_owned(),
            trimmed if trimmed == path => format!("Path={}", local.dir.display()),
            _ => line.to_owned(),
        })
        .map(|line| line + "\n")
        .collect()
}

/// A transfer whose source is the channel, reading the same files from
/// another URL. Only `Path=` changes: it is still a download, so sysupdate
/// checks `SHA256SUMS.gpg` and every hash itself.
fn relocate(text: &str, url: &str, mirror: &str) -> String {
    let path = format!("Path={url}");
    text.lines()
        .map(|line| match line.trim() {
            trimmed if trimmed == path => format!("Path={mirror}"),
            _ => line.to_owned(),
        })
        .map(|line| line + "\n")
        .collect()
}

/// Checks a release directory as sysupdate checks a download: SHA256SUMS
/// signed by the release key, and then every file beside it listed there
/// with the hash it has. A file it does not list is refused rather than
/// skipped, because sysupdate would install it all the same if its name
/// matched. With a key on the system the signature is required; without
/// one, as without one sysupdate verifies nothing, only the hashes are
/// checked.
pub fn verify_release(
    dir: &Path,
    pubring: &Path,
    work: &Path,
    events: &Sender<Event>,
) -> Result<(), String> {
    let sums = dir.join("SHA256SUMS");
    let sums_text = sums.to_string_lossy().into_owned();
    let signature = dir.join("SHA256SUMS.gpg");
    if pubring.exists() && signature.is_file() {
        let home = work.join("gnupg");
        fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
        let signature_text = signature.to_string_lossy().into_owned();
        // The options systemd-pull passes: only the given keyring, and any
        // key in it is trusted, since being in it is what trust means here.
        command(
            "gpg",
            &[
                "--homedir",
                &home.to_string_lossy(),
                "--no-options",
                "--no-default-keyring",
                "--no-auto-key-locate",
                "--no-auto-check-trustdb",
                "--batch",
                "--trust-model=always",
                &format!("--keyring={}", pubring.display()),
                "--verify",
                &signature_text,
                &sums_text,
            ],
            false,
            events,
        )?;
    } else if pubring.exists() {
        // The hashes come from the same place as the files: with a key on
        // the system, a release that is not signed is not this release.
        return Err("SHA256SUMS.gpg is missing, so the release is not signed".into());
    } else {
        let _ = events.send(Event::Line(format!(
            "{} is missing, so the release's signature is not checked",
            pubring.display()
        )));
    }

    let listed = parse_sums(&fs::read_to_string(&sums).map_err(|e| format!("{sums_text}: {e}"))?);
    let mut names: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name != "SHA256SUMS" && name != "SHA256SUMS.gpg")
        .collect();
    names.sort();
    for name in names {
        let Some(expected) = listed.iter().find(|(_, n)| *n == name).map(|(h, _)| h) else {
            return Err(format!("{name} is not in the release's SHA256SUMS"));
        };
        let path = dir.join(&name).to_string_lossy().into_owned();
        let out = command("sha256sum", &[&path], true, events)?;
        let actual = out.split_whitespace().next().unwrap_or_default();
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!("{name} does not match the release's SHA256SUMS"));
        }
        let _ = events.send(Event::Line(format!("{name}: OK")));
    }
    Ok(())
}

/// The (hash, file name) pairs of a SHA256SUMS file, in either of
/// sha256sum's text (`hash  name`) or binary (`hash *name`) forms.
pub fn parse_sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (hash, name) = line.split_once(' ')?;
            let name = name.strip_prefix([' ', '*']).unwrap_or(name);
            (hash.len() == 64 && !name.is_empty()).then(|| (hash.to_owned(), name.to_owned()))
        })
        .collect()
}

pub(crate) fn wait_for(path: &Path, timeout: Duration) -> Result<(), String> {
    let start = Instant::now();
    while !path.exists() {
        if start.elapsed() > timeout {
            return Err(format!("{} did not appear", path.display()));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Runs `program`, sending each line it logs to the installer. With `capture`,
/// standard output is returned rather than shown.
pub(crate) fn command(
    program: &str,
    args: &[&str],
    capture: bool,
    events: &Sender<Event>,
) -> Result<String, String> {
    let _ = events.send(Event::Line(format!("$ {program} {}", args.join(" "))));
    let mut child = Command::new(program)
        .args(args)
        // Plain text: the installer's details are not a terminal and show
        // escapes as-is.
        .env("SYSTEMD_COLORS", "0")
        .env("SYSTEMD_PAGER", "")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;

    let forward = |stream: Box<dyn Read + Send>| {
        let events = events.clone();
        thread::spawn(move || {
            // systemd-pull reports progress with carriage returns.
            for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
                for part in String::from_utf8_lossy(&line).split('\r') {
                    if !part.trim().is_empty() {
                        let _ = events.send(Event::Line(part.trim_end().to_owned()));
                    }
                }
            }
        })
    };
    let stderr = forward(Box::new(child.stderr.take().expect("piped")));
    let mut captured = String::new();
    let stdout = child.stdout.take().expect("piped");
    let stdout_thread = if capture {
        // What is captured is a short answer or a listing, not a download:
        // a program that says more than 16 MiB is stopped.
        let limit = 16 << 20;
        stdout
            .take(limit + 1)
            .read_to_string(&mut captured)
            .map_err(|e| format!("{program}: {e}"))?;
        if captured.len() as u64 > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{program} said more than {limit} bytes"));
        }
        None
    } else {
        Some(forward(Box::new(stdout)))
    };

    let status = child.wait().map_err(|e| format!("{program}: {e}"))?;
    let _ = stderr.join();
    if let Some(t) = stdout_thread {
        let _ = t.join();
    }
    if status.success() {
        Ok(captured)
    } else {
        Err(format!("{program} failed ({status})"))
    }
}
