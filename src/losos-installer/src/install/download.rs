//! Which source an install reads the release from, and that something came
//! of it.
use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;

use super::channel::channel;
use super::ghcr::{ghcr_refs, oci_files, oci_manifest, online_oci};
use super::transfers::{from_mirror, sysupdate};
use super::verify::PUBRING;
use super::{Event, Plan, Source, has_release, render_transfers, verify_release};
use crate::github;
use crate::held::Held;

pub(super) fn download(plan: &Plan, disk: &str, events: &Sender<Event>) -> Result<(), String> {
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
            let held = Held { dir };
            from_mirror(plan, disk, url, held.files()?, events)?;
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

/// Whether `dir` holds a UKI, without which the installed disk has nothing
/// to boot.
fn has_uki(dir: &Path) -> bool {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.path().extension().is_some_and(|ext| ext == "efi"))
}
