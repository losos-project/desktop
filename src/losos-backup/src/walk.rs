//! What in the home gets backed up, and how.
//!
//! The walk goes through the whole home without following symbolic links,
//! which on this OS mostly point into the Nix store. Nextcloud cannot hold
//! a link, so each is listed with its target ([`Tree::links`]), and the
//! list goes to LosOS cloud as one file a restore can make them again
//! from; a config that is a link goes to LosOS Git as one, which git holds. A directory holding a `.git` directory, or a bare repository,
//! is a repository: it goes to LosOS Git and the walk does not go into it.
//! The configs ([`is_config`]) go to LosOS Git as well, when there is an
//! account there. Every other regular file goes to LosOS cloud, apart from what can be
//! fetched or rebuilt again ([`EXCLUDED`], any `node_modules`, and any
//! directory tagged with a `CACHEDIR.TAG`, which cargo's `target`, ccache
//! and most other caches write), the backups' own settings and secrets,
//! and what the person lists in `~/.config/losos-backup/exclude`.

use std::{fs, io::Read, os::unix::fs::MetadataExt, path::Path};

mod excluded;
mod tree;

use excluded::excluded;
pub use excluded::{read_excluded, EXCLUDED};
pub use tree::{is_config, File, Link, Repo, Tree};

/// The first bytes of a valid `CACHEDIR.TAG` (bford.info/cachedir).
const CACHEDIR_SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";

/// How to walk.
#[derive(Debug, Default)]
pub struct Options {
    /// More paths to leave out, relative to the home.
    pub excluded: Vec<String>,
    /// Whether repositories are walked into as files instead: when no LosOS
    /// Git account is signed in to, so that they are still backed up.
    pub repos_as_files: bool,
}

/// Whether `dir` is tagged as a cache.
fn is_cache(dir: &Path) -> bool {
    let mut head = [0; CACHEDIR_SIGNATURE.len()];
    fs::File::open(dir.join("CACHEDIR.TAG"))
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok_and(|()| head == CACHEDIR_SIGNATURE)
}

/// Whether `dir` is a bare repository: HEAD, objects and refs, and no work
/// tree.
fn is_bare(dir: &Path) -> bool {
    dir.join("HEAD").is_file() && dir.join("objects").is_dir() && dir.join("refs").is_dir()
}

/// Walks `home`.
pub fn walk(home: &Path, options: &Options) -> Tree {
    let mut tree = Tree::default();
    let mut stack = vec![(home.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => {
                tree.unreadable.push(rel);
                continue;
            }
        };
        let mut names: Vec<_> = entries.flatten().collect();
        names.sort_by_key(|e| e.file_name());
        let mut subdirs = Vec::new();
        for entry in names {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                tree.unreadable
                    .push(format!("{rel}/{}", entry.file_name().to_string_lossy()));
                continue;
            };
            let child = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            if excluded(&child, options) {
                continue;
            }
            let Ok(meta) = entry.path().symlink_metadata() else {
                tree.unreadable.push(child);
                continue;
            };
            if meta.is_file() {
                tree.files.push(File {
                    rel: child,
                    size: meta.len(),
                    mtime: meta.mtime() * 1_000_000_000 + meta.mtime_nsec(),
                });
            } else if meta.is_dir() {
                subdirs.push((entry.path(), child));
            } else if meta.file_type().is_symlink() {
                // A target that is not UTF-8, or would break the list's
                // lines, cannot be listed.
                match fs::read_link(entry.path()).ok().and_then(|t| {
                    t.to_str()
                        .filter(|t| !t.contains(['\t', '\n']) && !child.contains(['\t', '\n']))
                        .map(str::to_owned)
                }) {
                    Some(target) => tree.links.push(Link { rel: child, target }),
                    None => tree.unreadable.push(child),
                }
            }
            // Sockets, FIFOs and devices have nothing to upload.
        }
        // Reversed, so the stack pops them in name order.
        for (path, child) in subdirs.into_iter().rev() {
            if is_cache(&path) {
                continue;
            }
            if !options.repos_as_files {
                let git = path.join(".git");
                if git.is_dir() || is_bare(&path) {
                    tree.repos.push(Repo {
                        bare: !git.is_dir(),
                        path,
                        rel: child,
                    });
                    continue;
                }
                // A `.git` file is a worktree or a submodule's checkout,
                // whose commits are in the repository it points to.
                if git.is_file() {
                    continue;
                }
            }
            tree.dirs.push(child.clone());
            stack.push((path, child));
        }
    }
    tree.dirs.sort();
    tree.repos.sort_by(|a, b| a.rel.cmp(&b.rel));
    tree
}
