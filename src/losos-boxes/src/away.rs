//! Entries for the boxes `losos` remembers, while they are not on this
//! network.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use losos_boxes::{LososBox, ENTRY_PREFIX};
use tracing::{debug, info, warn};

use super::entries::{remove, write_entry};
use super::losos::keyring_unlocked;
use super::paired;

/// How often `watch` reads which boxes `losos` remembers: a sign-in or a
/// sign-out shows within a minute.
const REMEMBER_EVERY: Duration = Duration::from_secs(60);

/// Writes an entry for each box `losos` remembers an edge address for
/// while it is not on this network, and removes it once `losos` forgets
/// the box, every [`REMEMBER_EVERY`] until `stop` closes. It reads nothing
/// while the keyring is locked, so it never brings up the keyring's
/// password window, and leaves the entries it wrote as they were.
pub(super) fn remembered(
    dir: &Path,
    present: &Mutex<BTreeSet<String>>,
    stop: &crossbeam_channel::Receiver<()>,
) {
    let mut away = BTreeSet::<String>::new();
    // Let the watcher test exercise repeated polls without waiting a minute.
    let every = std::env::var("LOSOS_BOXES_REMEMBER_EVERY_SECS")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .filter(|seconds| *seconds > 0)
        .map(Duration::from_secs)
        .unwrap_or(REMEMBER_EVERY);
    loop {
        if keyring_unlocked() {
            match Command::new("losos")
                .args(["--lang", "en", "hosts"])
                .output()
            {
                Ok(out) if out.status.success() => {
                    let listed = String::from_utf8_lossy(&out.stdout);
                    let remembered: Vec<(LososBox, String, String)> =
                        losos_boxes::remembered_boxes(&listed)
                            .into_iter()
                            .filter_map(|(url, edge)| Some((LososBox::at(&url)?, url, edge)))
                            .collect();
                    if let Err(e) = paired::report(!remembered.is_empty()) {
                        warn!(error = ?e, "cannot update paired-box state on the host");
                    }
                    let present = present.lock().unwrap_or_else(PoisonError::into_inner);
                    for (found, url, edge) in &remembered {
                        if present.contains(&found.host) {
                            away.remove(&found.host);
                            continue;
                        }
                        if let Err(e) =
                            write_entry(dir, &found.file_name(), &found.away_entry(url, edge))
                        {
                            warn!(host = %found.host, "{e:?}");
                            continue;
                        }
                        if away.insert(found.host.clone()) {
                            info!(host = %found.host, %edge, "box away from home");
                        }
                        if let Err(e) = write_entry(
                            dir,
                            &found.away_cloud_file_name(),
                            &found.away_cloud_entry(edge),
                        ) {
                            warn!(host = %found.host, "{e:?}");
                        }
                    }
                    let forgotten: Vec<String> = away
                        .iter()
                        .filter(|host| !remembered.iter().any(|(b, _, _)| &b.host == *host))
                        .cloned()
                        .collect();
                    for host in forgotten {
                        if present.contains(&host) {
                            away.remove(&host);
                        } else {
                            info!(%host, "box no longer remembered");
                            if let Err(e) =
                                remove(&dir.join(format!("{ENTRY_PREFIX}{host}.desktop")))
                            {
                                warn!(%host, "{e:?}");
                                continue;
                            }
                            if let Err(e) =
                                remove(&dir.join(format!("{ENTRY_PREFIX}{host}@cloud.desktop")))
                            {
                                warn!(%host, "{e:?}");
                                continue;
                            }
                            away.remove(&host);
                        }
                    }
                }
                Ok(out) => warn!(
                    status = %out.status,
                    error = %String::from_utf8_lossy(&out.stderr).trim(),
                    "losos hosts failed; preserving away entries"
                ),
                Err(e) => debug!(error = %e, "cannot run losos"),
            }
        }
        if !matches!(
            stop.recv_timeout(every),
            Err(crossbeam_channel::RecvTimeoutError::Timeout)
        ) {
            return;
        }
    }
}
