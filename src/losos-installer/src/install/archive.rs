//! A first install from the one archive a release's OCI artifact carries.
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;

use super::transfers::from_mirror;
use super::verify::{MANIFEST, PUBRING};
use super::{Event, Plan, command, verify_release};
use crate::github;
use crate::held::Held;
use crate::signature::SIGNATURE;
use crate::stage::Scratch;

mod members;

use members::check_members;

/// The OCI layer used to install an ISO's initial version in one download.
pub(super) const INITIAL_UPDATE_ARCHIVE: &str = "initial-update.tar.xz";

/// Installs the first version from the XZ archive carried by a release's OCI
/// artifact. The archive and all extracted files live on the target disk's
/// scratch partition, never in tmpfs. Payloads that are already XZ files
/// (the /usr and verity images) keep their existing compression; other update
/// files have an individual XZ layer inside the compressed tar archive.
pub(super) fn online_oci_archive(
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

        check_members(&archive_text, wanted, events)?;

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
            if MANIFEST.contains(&name.as_str()) {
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

        // Not a member of the archive: an ISO from before the release key
        // refuses one with a member it does not expect.
        if let Some(digest) = wanted.get(SIGNATURE).and_then(|file| file.urls.first()) {
            let output = scratch.mount.join(SIGNATURE).to_string_lossy().into_owned();
            let blob = format!("{repository}@{digest}");
            command(
                "oras",
                &["blob", "fetch", "--output", &output, &blob],
                false,
                events,
            )?;
        }

        // The original signed manifest hashes the restored payload names.
        // sysupdate then writes them into the selected empty slot.
        verify_release(&scratch.mount, Path::new(PUBRING), &plan.work, events)?;
        let held = Held {
            dir: &scratch.mount,
        };
        from_mirror(plan, disk, url, held.files()?, events)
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
