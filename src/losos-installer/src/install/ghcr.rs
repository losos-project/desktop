//! The release artifact on GHCR: its references, its manifest, and the files
//! of it an install fetches with oras.
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::Sender;

use super::archive::{INITIAL_UPDATE_ARCHIVE, online_oci_archive};
use super::transfers::from_mirror;
use super::verify::PUBRING;
use super::{Event, GitHub, Plan, command, verify_release};
use crate::github;
use crate::held::Held;
use crate::signature::SIGNATURE;
use crate::stage::{self, Scratch};

/// The versioned GHCR artifact for this ISO, and the channel's moving tag.
pub(super) fn ghcr_refs(release: &GitHub) -> (String, String) {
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

/// Fetches an OCI image manifest from GHCR. The artifact is public, so
/// oras can pull it without a token.
pub(super) fn oci_manifest(
    reference: &str,
    events: &Sender<Event>,
) -> Result<serde_json::Value, String> {
    let text = command("oras", &["manifest", "fetch", reference], true, events)?;
    serde_json::from_str(&text).map_err(|e| format!("{reference}: invalid OCI manifest: {e}"))
}

/// Files in the release artifact, keyed by their original file names. ORAS
/// records each pushed file's name in the standard OCI title annotation.
pub(super) fn oci_files(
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
        } else if name == format!("SHA256SUMS-{arch}.sig") {
            SIGNATURE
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
/// release's signed SHA256SUMS, and served to sysupdate by [`from_mirror`].
pub(super) fn online_oci(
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
        let held = Held {
            dir: &scratch.mount,
        };
        from_mirror(plan, disk, url, held.files()?, events)
    })();
    let removed = scratch.remove(disk, events);
    match (installed, removed) {
        (Ok(()), removed) => removed,
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(cleanup)) => Err(format!("{e}; cleanup also failed: {cleanup}")),
    }
}
