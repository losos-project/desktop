//! The list of the home's symbolic links in LosOS cloud, which holds none.

use std::{fs, os::unix::fs::MetadataExt};

use super::Index;
use crate::{cloud::Cloud, config::Paths, walk::Tree, Error};

/// Where LosOS cloud keeps the list of the home's symbolic links
/// ([`Tree::links_list`]), relative to the home's copy there. Not a name a
/// home file has, since the walk never lists the backups' own files.
pub const LINKS: &str = ".losos-backup-links.tsv";

/// Uploads the list of the home's links as [`LINKS`] when it changed.
/// Its copy in the state folder is rewritten only then, so its size and
/// time stand for its content in the index as a home file's do.
pub(super) fn put_links(
    paths: &Paths,
    cloud: &Cloud<'_>,
    tree: &Tree,
    index: &mut Index,
) -> Result<(), Error> {
    let list = tree.links_list();
    let local = paths.state.join("links.tsv");
    if fs::read_to_string(&local).ok().as_deref() != Some(list.as_str()) {
        fs::create_dir_all(&paths.state)?;
        fs::write(&local, &list)?;
    }
    let meta = fs::metadata(&local)?;
    let stamp = (meta.len(), meta.mtime() * 1_000_000_000 + meta.mtime_nsec());
    if index.files.get(LINKS) == Some(&stamp) {
        return Ok(());
    }
    cloud.put(LINKS, &local, meta.len(), meta.mtime())?;
    index.files.insert(LINKS.to_owned(), stamp);
    Ok(())
}

pub(super) fn keeps_links_list(tree: &Tree) -> bool {
    !tree.links.is_empty() || !tree.unreadable.is_empty()
}

pub(super) fn has_links_collision(tree: &Tree) -> bool {
    keeps_links_list(tree) && tree.files.iter().any(|file| file.rel == LINKS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk;

    #[test]
    fn an_incomplete_walk_keeps_the_synthetic_links_manifest() {
        let tree = Tree {
            unreadable: vec!["Documents/private".into()],
            ..Tree::default()
        };
        assert!(keeps_links_list(&tree));
        assert!(!keeps_links_list(&Tree::default()));
    }

    #[test]
    fn a_home_file_cannot_overwrite_the_synthetic_links_manifest() {
        let tree = Tree {
            files: vec![walk::File {
                rel: LINKS.into(),
                size: 0,
                mtime: 0,
            }],
            links: vec![walk::Link {
                rel: "link".into(),
                target: "target".into(),
            }],
            ..Tree::default()
        };
        assert!(has_links_collision(&tree));
        assert!(!has_links_collision(&Tree::default()));
    }
}
