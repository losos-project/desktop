//! sysupdate's transfers, rendered for the chosen disk and the source they
//! read from, and sysupdate run with them.
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;

use super::{Event, Plan, command};
use crate::attestation::Attestation;
use crate::github;
use crate::signature::ReleaseKey;
use crate::stage::Staged;

/// Stands for the target disk's device node in the transfer templates.
pub const TARGET: &str = "@TARGET@";

/// Where the rendered transfers read from.
#[derive(Debug, Clone, Copy)]
pub enum Source<'a> {
    /// The channel, as the OS wrote them.
    Channel,
    /// The channel's files at another URL, the release served by
    /// [`crate::github::Mirror`].
    Mirror { url: &'a str, mirror: &'a str },
}

/// Copies every transfer in `templates` into `out`, naming `disk` as the
/// partition target, and reading from `source`.
///
/// # Errors
/// When there are no transfers, or a file cannot be read or written.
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
            Source::Mirror { url, mirror } => relocate(&text, url, mirror),
        };
        let target = out.join(template.file_name().unwrap_or_default());
        fs::write(&target, text.replace(TARGET, disk)).map_err(|e| fail(&target, e))?;
    }
    Ok(())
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

/// `systemd-sysupdate update` with the transfers rendered under `plan.work`.
pub(super) fn sysupdate(plan: &Plan, events: &Sender<Event>) -> Result<(), String> {
    let definitions = format!("--definitions={}", plan.work.join("sysupdate.d").display());
    command(
        "systemd-sysupdate",
        &[&definitions, "update"],
        false,
        events,
    )
    .map(|_| ())
}

/// Runs sysupdate against `files` served from [`github::Mirror`] in place of
/// the channel at `url`: a download, so sysupdate checks the GPG signature
/// and every hash on the bytes it writes. The release key's signature and
/// GitHub's attestation are checked here first, which sysupdate cannot do.
pub(super) fn from_mirror(
    plan: &Plan,
    disk: &str,
    url: &str,
    mut files: BTreeMap<String, Staged>,
    events: &Sender<Event>,
) -> Result<(), String> {
    ReleaseKey::on_this_iso().check(&mut files, &plan.work, events)?;
    Attestation::on_this_iso().check(&files, events)?;
    let mirror =
        github::Mirror::new(files).map_err(|e| format!("serving the release to sysupdate: {e}"))?;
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
}
