//! A repository of the home's as git reads it for a backup: its commits and
//! files, without its own configuration.
//!
//! A repository's configuration can name programs for git to run: hooks, a
//! file system monitor, filters, another address or transport for a push.
//! An app or an unpacked archive may have written it, so git is never run on
//! the repository itself. It runs on a scratch one LosOS makes for each
//! push, which has the repository's objects, refs and a copy of its index,
//! and a configuration of LosOS's own.

mod snapshot;

use std::{
    ffi::OsStr,
    fs,
    io::ErrorKind,
    os::unix::{ffi::OsStrExt as _, fs::symlink},
    path::{Path, PathBuf},
};

use crate::{
    forge::{git, git_bytes},
    walk::Repo,
    Error,
};

/// The scratch repository, removed again when it is dropped.
pub struct Scratch<'a> {
    repo: &'a Repo,
    /// The repository's own Git directory.
    own: PathBuf,
    dir: PathBuf,
    /// Whether it has no working tree.
    bare: bool,
    /// Whether some of its objects may be only on the server it is from.
    partial: bool,
}

impl<'a> Scratch<'a> {
    /// What LosOS's configuration takes over from the repository's: how its
    /// objects and refs are stored and its files are read. None of these
    /// names a program or an address.
    const KEPT: [&'static str; 9] = [
        "extensions.objectformat",
        "extensions.refstorage",
        "core.autocrlf",
        "core.eol",
        "core.excludesfile",
        "core.filemode",
        "core.ignorecase",
        "core.sparsecheckout",
        "core.symlinks",
    ];

    /// Makes the one for `repo` at `dir`, in place of what an interrupted
    /// run left there.
    pub fn of(repo: &'a Repo, dir: &Path) -> Result<Self, Error> {
        let own = if repo.bare {
            repo.path.clone()
        } else {
            repo.path.join(".git")
        };
        let mut scratch = Self {
            repo,
            own,
            dir: dir.to_owned(),
            bare: repo.bare,
            partial: false,
        };
        if dir.exists() {
            fs::remove_dir_all(dir)?;
        }
        for made in ["objects/info", "info"] {
            fs::create_dir_all(scratch.dir.join(made))?;
        }
        // Quoted, as a path may hold any character but NUL.
        let objects = scratch.own.join("objects");
        let mut alternates = b"\"".to_vec();
        for byte in objects.as_os_str().as_bytes() {
            alternates.extend(format!("\\{byte:03o}").bytes());
        }
        alternates.extend(b"\"\n");
        fs::write(scratch.dir.join("objects/info/alternates"), alternates)?;
        // Only read, and by git's own reader of either kind of ref storage.
        for refs in ["refs", "packed-refs", "reftable"] {
            symlink(scratch.own.join(refs), scratch.dir.join(refs))?;
        }
        for name in [
            "HEAD",
            "shallow",
            "index",
            "info/exclude",
            "info/attributes",
        ] {
            scratch.copy(OsStr::new(name))?;
        }
        // The rest of an index that is split.
        for entry in fs::read_dir(&scratch.own)?.flatten() {
            if entry.file_name().as_bytes().starts_with(b"sharedindex.") {
                scratch.copy(&entry.file_name())?;
            }
        }
        scratch.configure()?;
        Ok(scratch)
    }

    fn copy(&self, name: &OsStr) -> Result<(), Error> {
        match fs::copy(self.own.join(name), self.dir.join(name)) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Writes LosOS's configuration. The repository's is read as a file,
    /// without what it includes, and one that is damaged counts as empty.
    fn configure(&mut self) -> Result<(), Error> {
        let mut config = "[core]\n\trepositoryformatversion = 1\n\tbare = true\n\t\
                          hooksPath = /dev/null\n\tfsmonitor = false\n"
            .to_owned();
        let own = self.own.join("config").display().to_string();
        let list = ["config", "--file", &own, "--no-includes", "--list", "-z"];
        for entry in git(Path::new("/"), &list, &[])
            .unwrap_or_default()
            .split('\0')
        {
            let (key, value) = entry.split_once('\n').unwrap_or((entry, "true"));
            if key == "core.bare" {
                self.bare |= value == "true";
            }
            self.partial |= key.ends_with(".promisor") || key == "extensions.partialclone";
            if let Some((section, name)) = key.split_once('.').filter(|_| Self::KEPT.contains(&key))
            {
                let value = value
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n");
                config += &["[", section, "]\n\t", name, " = \"", &value, "\"\n"].concat();
            }
        }
        Ok(fs::write(self.dir.join("config"), config)?)
    }

    /// Runs git on the scratch repository and returns what it printed.
    pub fn git(&self, args: &[&str], env: &[(String, String)]) -> Result<String, Error> {
        let out = self.run(&self.dir, args, env.to_vec(), None)?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    fn run(
        &self,
        at: &Path,
        args: &[&str],
        mut env: Vec<(String, String)>,
        input: Option<&[u8]>,
    ) -> Result<Vec<u8>, Error> {
        env.push(("GIT_DIR".to_owned(), self.dir.display().to_string()));
        git_bytes(at, args, &env, input).map_err(|e| {
            if self.partial {
                Error::new(format!(
                    "{e}. It is a partial clone, and what it left on its server is not backed up"
                ))
            } else {
                e
            }
        })
    }

    /// The Git LFS stores with the repository's objects: its own, and the
    /// one a filter of the person's own fills while [`Self::snapshot`] runs.
    pub fn lfs_stores(&self) -> [PathBuf; 2] {
        [&self.own, &self.dir].map(|dir| dir.join("lfs/objects"))
    }
}

impl Drop for Scratch<'_> {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests;
