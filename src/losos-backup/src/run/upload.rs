//! Bringing LosOS cloud's copy of the home up to date.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tracing::info;

use super::{
    changed::put_changed,
    delete::delete_gone,
    links::{has_links_collision, put_links, LINKS},
    Report,
};
use crate::{
    boxes::Route,
    cloud::{self, Cloud},
    config::{self, Account, Paths},
    walk::{self, Tree},
    Error,
};

/// What is in LosOS cloud: `files.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Index {
    /// The box, account and computer it is for; another starts it over.
    pub owner: String,
    /// Each file's path, with the size and time it had when uploaded.
    pub files: BTreeMap<String, (u64, i64)>,
    /// The folders made.
    pub dirs: BTreeSet<String>,
}

/// Brings LosOS cloud's copy of the home in step with `tree`.
#[allow(clippy::too_many_arguments)]
pub(super) fn upload(
    paths: &Paths,
    agent: &ureq::Agent,
    route: &Route,
    account: &Account,
    password: &str,
    host: &str,
    tree: &Tree,
    report: &mut Report,
) -> Result<(), Error> {
    let links_collision = has_links_collision(tree);
    if links_collision {
        report.fail_file(format!("~/{LINKS}: reserved for symbolic-link metadata"));
    }

    let cloud = Cloud::new(
        agent,
        cloud::base(&route.name),
        &account.login,
        &account.user,
        password,
        host,
    );
    let owner = format!("{}/{}/{host}", route.name, account.user);
    let mut index: Index = config::load(&paths.index_file())?;
    if index.owner != owner {
        index = Index {
            owner,
            ..Index::default()
        };
    }
    cloud.prepare()?;

    let new_dirs: Vec<&String> = tree
        .dirs
        .iter()
        .filter(|d| !index.dirs.contains(*d))
        .collect();
    for dir in new_dirs {
        match cloud.mkcol(dir) {
            Ok(()) => {
                index.dirs.insert(dir.clone());
            }
            Err(e) if e.unreachable => return Err(e),
            Err(e) => report.fail_file(format!("~/{dir}: {e}")),
        }
    }

    let changed: Vec<&walk::File> = tree
        .files
        .iter()
        .filter(|file| !links_collision || file.rel != LINKS)
        .filter(|f| index.files.get(&f.rel) != Some(&(f.size, f.mtime)))
        .collect();
    let eligible = tree
        .files
        .iter()
        .filter(|file| !links_collision || file.rel != LINKS)
        .count();
    report.unchanged = (eligible - changed.len()) as u64;
    info!(
        changed = changed.len(),
        unchanged = report.unchanged,
        "uploading"
    );
    let unreachable = put_changed(paths, &cloud, changed, &mut index, report);
    if let Some(e) = unreachable {
        config::save(&paths.index_file(), &index, false)?;
        return Err(e);
    }

    if !tree.links.is_empty() && tree.unreadable.is_empty() && !links_collision {
        if let Err(e) = put_links(paths, &cloud, tree, &mut index) {
            if e.unreachable {
                config::save(&paths.index_file(), &index, false)?;
                return Err(e);
            }
            report.fail_file(format!("the list of symbolic links: {e}"));
        }
    }

    let result = delete_gone(&cloud, tree, &mut index, report);
    config::save(&paths.index_file(), &index, false)?;
    result
}
