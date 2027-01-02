//! Asking, before the disk is erased, whether there is a release to install.
use std::sync::mpsc::Sender;

use super::channel::fetch_index;
use super::ghcr::{ghcr_refs, oci_manifest};
use super::{Event, Plan, command, explain_failure, has_release};
use crate::attestation::Attestation;
use crate::github;
use crate::held::Held;
use crate::signature::ReleaseKey;
use crate::stage;

/// Confirms a release can be read, and that the release key signed it and
/// GitHub attested it, before the disk is erased.
///
/// A missing registry image falls through to the channel index. When every
/// source refuses, the partition table is left as it was. A registry image's
/// signature is only checked once it is pulled, onto the new partitions.
pub(super) fn confirm_source(plan: &Plan, events: &Sender<Event>) -> Result<(), String> {
    if let Some(dir) = plan.local.as_deref().filter(|dir| has_release(dir)) {
        let mut files = Held { dir }.files()?;
        ReleaseKey::on_this_iso().check(&mut files, &plan.work, events)?;
        return Attestation::on_this_iso().check(&files, events);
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
        let text = fetch_index(index, events).map_err(|e| explain_failure(&e, true))?;
        return ReleaseKey::on_this_iso()
            .check_listed(&stage::index_files(&text), &plan.work, events)
            .and_then(|files| match files {
                Some(files) => Attestation::on_this_iso().check(&files, events),
                None => Ok(()),
            })
            .map_err(|e| explain_failure(&e, true));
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
