//! Pushing a repository: its branches and tags, its uncommitted work and its
//! Git LFS objects.

use std::{collections::BTreeSet, path::Path};

use super::{Forge, UNCOMMITTED};
use crate::{scratch::Scratch, walk::Repo, Error};

impl Forge<'_> {
    /// Pushes `repo` to `name`, made first if need be. Returns whether
    /// there was anything to push: a repository with no commit has not.
    ///
    /// # Errors
    /// When git fails, or the box cannot be reached or refuses it.
    pub fn push(&self, repo: &Repo, name: &str, host: &str, scratch: &Path) -> Result<bool, Error> {
        let scratch = Scratch::of(repo, scratch)?;
        let list = [
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/tags",
        ];
        let local: BTreeSet<String> = scratch
            .git(&list, &[])?
            .lines()
            .map(str::to_owned)
            .collect();
        if local.is_empty() {
            return Ok(false);
        }
        self.ensure(
            name,
            &format!("~/{} on {host}, backed up by LosOS Desktop", repo.rel),
        )?;
        let url = self.url(name);
        let env = self.env();
        let remote: BTreeSet<String> = scratch
            .git(&["ls-remote", "--heads", &url], &env)?
            .lines()
            .filter_map(|l| l.split_whitespace().nth(1))
            .map(str::to_owned)
            .collect();
        let mut refspecs = vec![
            "+refs/heads/*:refs/heads/*".to_owned(),
            "+refs/tags/*:refs/tags/*".to_owned(),
        ];
        let uncommitted = format!("refs/heads/{UNCOMMITTED}");
        match scratch.snapshot(host)? {
            Some(commit) => refspecs.push(format!("+{commit}:{uncommitted}")),
            None if remote.contains(&uncommitted) => refspecs.push(format!(":{uncommitted}")),
            None => {}
        }
        for gone in remote
            .iter()
            .filter(|r| !local.contains(*r) && **r != uncommitted)
        {
            refspecs.push(format!(":{gone}"));
        }
        let mut args = vec!["push", "--porcelain", "--quiet", url.as_str()];
        args.extend(refspecs.iter().map(String::as_str));
        scratch.git(&args, &env)?;
        self.push_lfs(&scratch, &url)?;
        Ok(true)
    }
}
