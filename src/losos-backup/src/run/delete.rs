//! Deleting from LosOS cloud what is gone from the home.

use std::collections::BTreeSet;

use tracing::warn;

use super::{
    links::{keeps_links_list, LINKS},
    Index, Report,
};
use crate::{cloud::Cloud, walk::Tree, Error};

/// Deletes from LosOS cloud what is no longer in the home: each folder
/// gone with everything in it, then each file gone from a folder that is
/// still there. Nothing under a path the walk could not read, and nothing
/// at all when the home came up empty, which is a home not there rather
/// than one emptied.
pub(super) fn delete_gone(
    cloud: &Cloud<'_>,
    tree: &Tree,
    index: &mut Index,
    report: &mut Report,
) -> Result<(), Error> {
    if tree.files.is_empty() && tree.dirs.is_empty() && !index.files.is_empty() {
        warn!("the home is empty: deleting nothing");
        return Ok(());
    }
    let under = |path: &str, dir: &str| {
        path.starts_with(dir) && path.as_bytes().get(dir.len()) == Some(&b'/')
    };
    let kept = |path: &str| {
        tree.unreadable
            .iter()
            .any(|u| u.is_empty() || path == u || under(path, u))
    };
    let dirs: BTreeSet<&str> = tree.dirs.iter().map(String::as_str).collect();
    let mut files: BTreeSet<&str> = tree.files.iter().map(|f| f.rel.as_str()).collect();
    // The list of links stays while there are any.
    if keeps_links_list(tree) {
        files.insert(LINKS);
    }
    let gone_dirs: Vec<String> = index
        .dirs
        .iter()
        .filter(|d| !dirs.contains(d.as_str()) && !kept(d))
        .cloned()
        .collect();
    let mut deleted_dirs: Vec<String> = Vec::new();
    for dir in gone_dirs {
        if deleted_dirs.iter().any(|d| under(&dir, d)) {
            continue;
        }
        match cloud.delete(&dir) {
            Ok(()) => {
                report.deleted += 1;
                index.files.retain(|f, _| !under(f, &dir));
                index.dirs.retain(|d| *d != dir && !under(d, &dir));
                deleted_dirs.push(dir);
            }
            Err(e) if e.unreachable => return Err(e),
            Err(e) => report.fail_file(format!("~/{dir}: {e}")),
        }
    }
    let gone_files: Vec<String> = index
        .files
        .keys()
        .filter(|f| !files.contains(f.as_str()) && !kept(f))
        .cloned()
        .collect();
    for file in gone_files {
        match cloud.delete(&file) {
            Ok(()) => {
                report.deleted += 1;
                index.files.remove(&file);
            }
            Err(e) if e.unreachable => return Err(e),
            Err(e) => report.fail_file(format!("~/{file}: {e}")),
        }
    }
    Ok(())
}
