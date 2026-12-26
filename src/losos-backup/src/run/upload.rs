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

/// What a run needs to bring LosOS cloud up to date.
pub(super) struct Upload<'a> {
    pub paths: &'a Paths,
    /// Accepts only the box's certificate.
    pub agent: &'a ureq::Agent,
    pub route: &'a Route,
    pub account: &'a Account,
    /// The account's app password.
    pub password: &'a str,
    /// This computer's name, which the copy is filed under.
    pub host: &'a str,
    pub tree: &'a Tree,
}

impl Upload<'_> {
    /// Brings LosOS cloud's copy of the home in step with the tree.
    pub(super) fn run(&self, report: &mut Report) -> Result<(), Error> {
        let Self { paths, tree, .. } = *self;
        let links_collision = has_links_collision(tree);
        if links_collision {
            report.fail_file(format!("~/{LINKS}: reserved for symbolic-link metadata"));
        }

        let cloud = self.cloud();
        let mut index = self.index()?;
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

    /// The computer's copy of the home on the box.
    fn cloud(&self) -> Cloud<'_> {
        Cloud::new(
            self.agent,
            cloud::base(&self.route.name),
            &self.account.login,
            &self.account.user,
            self.password,
            self.host,
        )
    }

    /// What was uploaded so far, or nothing when that was for another box,
    /// account or computer.
    fn index(&self) -> Result<Index, Error> {
        let owner = format!("{}/{}/{}", self.route.name, self.account.user, self.host);
        let index: Index = config::load(&self.paths.index_file())?;
        if index.owner == owner {
            return Ok(index);
        }
        Ok(Index {
            owner,
            ..Index::default()
        })
    }
}
