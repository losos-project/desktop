//! Pushing the configs to their own repository, as a history.

use std::{fs, path::Path};

use super::{
    git::{git, git_bytes, ident},
    Forge,
};
use crate::Error;

impl Forge<'_> {
    /// Commits `files`, paths relative to `home`, as `main` of the
    /// repository `name`, made first if need be, on top of the box's `main`,
    /// and pushes it. `git_dir` is this computer's copy, a bare repository
    /// with an index of its own. Returns whether it pushed a commit: not
    /// when nothing changed since the box's.
    pub fn push_files(
        &self,
        home: &Path,
        files: &[&str],
        name: &str,
        host: &str,
        git_dir: &Path,
    ) -> Result<bool, Error> {
        if files.is_empty() {
            return Ok(false);
        }
        if !git_dir.join("HEAD").is_file() {
            fs::create_dir_all(git_dir)?;
            git(
                git_dir,
                &["init", "--bare", "--quiet", "--initial-branch=main"],
                &[],
            )?;
        }
        self.ensure(
            name,
            &format!("The configs on {host}, backed up by LosOS Desktop"),
        )?;
        let url = self.url(name);
        let mut env = self.env();
        env.push(("GIT_DIR".to_owned(), git_dir.display().to_string()));
        // The box's main, fetched every run: it is where the history goes
        // on from, so this computer's copy can be lost, and an edit made on
        // the box is a parent rather than a push refused.
        let theirs = "refs/remotes/box/main";
        let parent = if git(home, &["ls-remote", "--heads", &url, "main"], &env)?
            .trim()
            .is_empty()
        {
            None
        } else {
            git(
                home,
                &[
                    "fetch",
                    "--quiet",
                    "--no-tags",
                    &url,
                    &format!("+main:{theirs}"),
                ],
                &env,
            )?;
            Some(git(home, &["rev-parse", theirs], &env)?.trim().to_owned())
        };
        // A new index each run holding exactly these files, read from the
        // home: update-index takes the paths as they are, so nothing is
        // left out by an ignore file or read as a pattern.
        let index = git_dir.join("backup-index");
        let _ = fs::remove_file(&index);
        let mut tree_env = env.clone();
        tree_env.push(("GIT_INDEX_FILE".to_owned(), index.display().to_string()));
        tree_env.push(("GIT_WORK_TREE".to_owned(), home.display().to_string()));
        let list = files.iter().fold(Vec::new(), |mut list, f| {
            list.extend_from_slice(f.as_bytes());
            list.push(0);
            list
        });
        git_bytes(
            home,
            &["update-index", "--add", "-z", "--stdin"],
            &tree_env,
            Some(&list),
        )?;
        let tree = git(home, &["write-tree"], &tree_env)?.trim().to_owned();
        let _ = fs::remove_file(&index);
        if let Some(parent) = &parent {
            let theirs = git(home, &["rev-parse", &format!("{parent}^{{tree}}")], &env)?;
            if theirs.trim() == tree {
                return Ok(false);
            }
        }
        let mut commit_env = env.clone();
        commit_env.extend(ident(host));
        let message = format!("The configs on {host}");
        let mut args = vec!["commit-tree", tree.as_str(), "-m", &message];
        if let Some(parent) = &parent {
            args.extend(["-p", parent.as_str()]);
        }
        let commit = git(home, &args, &commit_env)?.trim().to_owned();
        // Not forced: the commit is on top of the box's main, so anything
        // else there since is a refusal to report, not history to drop.
        git(
            home,
            &[
                "push",
                "--porcelain",
                "--quiet",
                &url,
                &format!("{commit}:refs/heads/main"),
            ],
            &env,
        )?;
        Ok(true)
    }
}
