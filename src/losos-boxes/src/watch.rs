//! `losos-boxes watch` and `losos-boxes list`: the boxes found, as entries
//! in the app list or as lines.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use losos_boxes::{Change, Opens, ENTRY_PREFIX};
use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::{info, warn};

use super::away::remembered;
use super::discover::run;
use super::entries::{clear, remove, write_entry};

/// How long `list` browses: mDNS answers a query within a second, and
/// resolved asks again shortly after.
const LIST_FOR: Duration = Duration::from_secs(4);

/// Keeps one entry per box present, until resolved stops browsing, which
/// the service restarts after. Entries from an earlier run go first: their
/// boxes may have left while nothing watched.
///
/// A box `losos` remembers an edge address for gets an entry too while it
/// is not on this network (`remembered`), so it can be reached away from
/// home. Its entry is the same file, and the box's own replaces it as soon
/// as the box is found here.
pub(super) fn watch(dir: &Path, opens: Opens) -> Result<()> {
    clear(dir)?;
    std::fs::create_dir_all(dir)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot create {}", dir.display()))?;
    info!(dir = %dir.display(), "watching for LosOS boxes");
    // The hosts found on this network, which a remembered box's entry must
    // not replace; held while either side writes, so neither overwrites
    // the other's newer entry.
    let present = Mutex::new(BTreeSet::<String>::new());
    let (stop_tx, stop) = crossbeam_channel::bounded::<()>(0);
    std::thread::scope(|scope| {
        scope.spawn(|| remembered(dir, &present, &stop));
        let watched = run(None, |change| {
            let mut present = present.lock().unwrap_or_else(PoisonError::into_inner);
            let written = match change {
                Change::Write(found) => {
                    info!(host = %found.host, version = ?found.version, "box present");
                    present.insert(found.host.clone());
                    remove(&dir.join(found.away_cloud_file_name()))?;
                    write_entry(dir, &found.file_name(), &found.desktop_entry(opens))
                }
                Change::Remove(file) => {
                    info!(%file, "box gone");
                    if let Some(host) = file
                        .strip_prefix(ENTRY_PREFIX)
                        .and_then(|f| f.strip_suffix(".desktop"))
                    {
                        present.remove(host);
                    }
                    remove(&dir.join(file))
                }
            };
            // One box's entry that cannot be written is not the end of
            // watching the others.
            if let Err(e) = written {
                warn!(error = ?e, "cannot update a box's entry");
            }
            Ok(())
        });
        drop(stop_tx);
        watched
    })?;
    Ok(())
}

/// Prints the boxes found within a few seconds, one per line.
pub(super) fn list() -> Result<()> {
    let boxes = run(Some(Instant::now() + LIST_FOR), |_| Ok(()))?;
    let mut out = io::stdout().lock();
    for found in boxes.iter() {
        let version = found.version.as_deref().unwrap_or("");
        writeln!(out, "{}\t{}\t{version}", found.name(), found.url()).into_diagnostic()?;
    }
    Ok(())
}
