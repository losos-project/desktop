//! Uploading the files that changed, a few at once.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use tracing::warn;

use super::{Index, Report};
use crate::{
    cloud::Cloud,
    config::{self, Paths},
    walk, Error,
};

/// How many files go up at once.
pub const UPLOADERS: usize = 4;

/// Failures to reach the box in a row after which a run stops.
pub const UNREACHABLE_STOP: usize = 8;

/// Uploads `changed`, noting each file in `index` and `report`. Returns the
/// error that stopped it, when the box could no longer be reached.
pub(super) fn put_changed(
    paths: &Paths,
    cloud: &Cloud<'_>,
    changed: Vec<&walk::File>,
    index: &mut Index,
    report: &mut Report,
) -> Option<Error> {
    let stop = AtomicBool::new(false);
    let mut unreachable = None;
    let mut saved = Instant::now();
    std::thread::scope(|scope| {
        let (work, todo) = crossbeam_channel::bounded::<&walk::File>(UPLOADERS * 4);
        let (done, results) = crossbeam_channel::unbounded();
        for _ in 0..UPLOADERS {
            let (todo, done) = (todo.clone(), done.clone());
            scope.spawn(move || {
                for file in todo {
                    let result = cloud.put(
                        &file.rel,
                        &paths.home.join(&file.rel),
                        file.size,
                        file.mtime.div_euclid(1_000_000_000),
                    );
                    if done.send((file, result)).is_err() {
                        break;
                    }
                }
            });
        }
        drop((todo, done));
        let stop = &stop;
        scope.spawn(move || {
            for file in changed {
                if stop.load(Ordering::Relaxed) || work.send(file).is_err() {
                    break;
                }
            }
        });
        let mut in_a_row = 0;
        for (file, result) in results {
            match result {
                Ok(()) => {
                    in_a_row = 0;
                    report.uploaded += 1;
                    report.bytes += file.size;
                    index
                        .files
                        .insert(file.rel.clone(), (file.size, file.mtime));
                }
                Err(e) if e.unreachable => {
                    in_a_row += 1;
                    report.fail_file(format!("~/{}: {e}", file.rel));
                    if in_a_row >= UNREACHABLE_STOP {
                        stop.store(true, Ordering::Relaxed);
                        unreachable.get_or_insert(e);
                    }
                }
                Err(e) => report.fail_file(format!("~/{}: {e}", file.rel)),
            }
            // Kept as it goes, so a first backup that stops partway picks
            // up where it was.
            if saved.elapsed() > Duration::from_secs(30) {
                if let Err(e) = config::save(&paths.index_file(), index, false) {
                    warn!(error = %e, "cannot keep the index");
                }
                saved = Instant::now();
            }
        }
    });
    unreachable
}
