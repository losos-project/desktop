//! The commit of what a repository's owner has not committed yet.

use std::{ffi::OsStr, fs, os::unix::ffi::OsStrExt as _, path::Path};

use super::Scratch;
use crate::{forge::ident, Error};

impl Scratch<'_> {
    /// A commit of the work tree as it is, on top of `HEAD`, when it differs
    /// from `HEAD`. Nothing of the repository's own changes.
    pub fn snapshot(&self, host: &str) -> Result<Option<String>, Error> {
        let head = ["rev-parse", "--verify", "--quiet", "HEAD^{tree}"];
        let Some(head) = self.git(&head, &[]).ok().filter(|_| !self.bare) else {
            return Ok(None);
        };
        // git looks for changes in a submodule by running itself there, with
        // the submodule's own configuration. One that is not in the index is
        // only a directory to add, whose HEAD git reads by itself.
        let list = self.on_files(&["ls-files", "--stage", "-t", "-z"], None)?;
        let submodules: Vec<Submodule> = list
            .split(|b| *b == 0)
            .filter_map(Submodule::listed)
            .collect();
        self.index(submodules.iter().map(|s| s.row(b"0")))?;
        self.on_files(&["add", "--all", "--sparse"], None)?;
        let absent = submodules.iter().filter(|s| s.is_absent(&self.repo.path));
        self.index(absent.map(|s| s.row(b"160000")))?;
        let tree = self.git(&["write-tree"], &[])?;
        if tree == head {
            return Ok(None);
        }
        let message = format!("Uncommitted changes in ~/{} on {host}", self.repo.rel);
        let commit = ["commit-tree", tree.trim(), "-p", "HEAD", "-m", &message];
        Ok(Some(self.git(&commit, &ident(host))?.trim().to_owned()))
    }

    fn index(&self, rows: impl Iterator<Item = Vec<u8>>) -> Result<(), Error> {
        let rows: Vec<u8> = rows.flatten().collect();
        self.on_files(&["update-index", "-z", "--index-info"], Some(&rows))?;
        Ok(())
    }

    /// Runs git with the repository's working tree.
    fn on_files(&self, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, Error> {
        let files = &self.repo.path;
        let env = vec![("GIT_WORK_TREE".to_owned(), files.display().to_string())];
        self.run(files, args, env, input)
    }
}

/// A submodule in the index.
struct Submodule<'a> {
    commit: &'a [u8],
    path: &'a [u8],
    /// A sparse checkout leaves it out.
    skipped: bool,
}

impl<'a> Submodule<'a> {
    /// From a line of `git ls-files --stage -t`, if it is one:
    /// `H 160000 <commit> 0<tab><path>`.
    fn listed(line: &'a [u8]) -> Option<Self> {
        let tab = line.iter().position(|b| *b == b'\t')?;
        let mut words = line[..tab].split(|b| *b == b' ');
        let tag = words.next()?;
        words.next().filter(|mode| *mode == b"160000")?;
        Some(Self {
            commit: words.next()?,
            path: &line[tab + 1..],
            skipped: tag == b"S",
        })
    }

    /// A line for `git update-index -z --index-info`, where mode 0 removes.
    fn row(&self, mode: &[u8]) -> Vec<u8> {
        [mode, b" ", self.commit, b"\t", self.path, b"\0"].concat()
    }

    /// Whether it is not checked out, which is not a change: an empty
    /// directory, or nothing in a sparse checkout.
    fn is_absent(&self, files: &Path) -> bool {
        match fs::read_dir(files.join(OsStr::from_bytes(self.path))) {
            Ok(mut inside) => inside.next().is_none(),
            Err(_) => self.skipped,
        }
    }
}
