//! The channel's newest release, by its index or read by sysupdate itself.
use std::collections::BTreeMap;
use std::sync::mpsc::Sender;

use super::transfers::{from_mirror, sysupdate};
use super::{Event, Plan, Source, command, render_transfers};
use crate::github;
use crate::stage::{self, Scratch};

/// The channel's newest release: fetched with aria2 from the assets the
/// index names when there is one, and otherwise read by sysupdate from the
/// channel's URL itself, as an update reads it.
pub(super) fn channel(
    plan: &Plan,
    disk: &str,
    url: &str,
    events: &Sender<Event>,
) -> Result<(), String> {
    let Some(index) = &plan.index else {
        let transfers = plan.work.join("sysupdate.d");
        render_transfers(&plan.sysupdate_templates, &transfers, disk, Source::Channel)?;
        let _ = events.send(Event::Line(
            "sysupdate reads this channel itself, so only the GPG signature is checked.".into(),
        ));
        return sysupdate(plan, events);
    };
    let text = fetch_index(index, events)?;
    online(plan, disk, url, &stage::index_files(&text), None, events)
}

/// The channel's index, which says where the files of its release are.
pub(super) fn fetch_index(index: &str, events: &Sender<Event>) -> Result<String, String> {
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
            index,
        ],
        true,
        events,
    )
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
        from_mirror(plan, disk, url, staged, events)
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
