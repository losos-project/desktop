mod hostile;

use std::process::Command;

use super::*;
use crate::forge::ident;

/// A folder for a test's repositories, removed again after it.
struct Fixture {
    dir: PathBuf,
    repo: Repo,
}

impl Fixture {
    /// With a repository `t` in it that has a commit, or none without git.
    fn new(name: &str, init: &[&str]) -> Option<Self> {
        Command::new("git").arg("--version").output().ok()?;
        let dir = std::env::temp_dir().join(format!("losos-backup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("t");
        fs::create_dir_all(&path).unwrap();
        let new = Self {
            dir,
            repo: Repo {
                path,
                rel: "src/t".into(),
                bare: false,
            },
        };
        new.git(&[&["init", "-q", "-b", "main"], init].concat());
        new.write("a.txt", "one");
        new.write(".gitignore", "build/\n");
        new.commit();
        Some(new)
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.repo.path.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.repo.path, args, &ident("pc")).unwrap()
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "more"]);
    }

    fn scratch(&self) -> Scratch<'_> {
        Scratch::of(&self.repo, &self.dir.join("scratch")).unwrap()
    }

    fn files(scratch: &Scratch, commit: &str) -> Vec<String> {
        let list = scratch.git(&["ls-tree", "-r", "--name-only", commit], &[]);
        list.unwrap().lines().map(str::to_owned).collect()
    }

    /// Pushes to a bare repository at `url`, as `Forge::push` does.
    fn push(&self, scratch: &Scratch, url: &str, commit: &str) {
        let bare = self.dir.join("box.git").display().to_string();
        let format = self.git(&["rev-parse", "--show-object-format"]);
        let format = format!("--object-format={}", format.trim());
        self.git(&["init", "-q", "--bare", &format, &bare]);
        let all = "+refs/heads/*:refs/heads/*";
        let own = format!("+{commit}:refs/heads/uncommitted");
        scratch.git(&["push", "-q", url, all, &own], &[]).unwrap();
        for branch in ["main", "uncommitted"] {
            git(Path::new(&bare), &["rev-parse", branch], &[]).unwrap();
        }
        git(Path::new(&bare), &["fsck", "--strict"], &[]).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A change to a commit, an untracked file and an ignored one: the snapshot
/// holds the first two and leaves the repository as it was.
#[test]
fn snapshots_uncommitted_work_without_touching_the_repository() {
    for init in [
        &["--object-format=sha1"],
        &["--object-format=sha256"],
        // Where git has it, a store of refs that is not files.
        &["--ref-format=reftable"],
    ] {
        if init[0].contains("reftable")
            && !Command::new("git")
                .args(["init", "-h"])
                .output()
                .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("ref-format"))
        {
            continue;
        }
        let Some(home) = Fixture::new("snapshot", init) else {
            return;
        };
        assert_eq!(home.scratch().snapshot("pc").unwrap(), None);
        home.write("a.txt", "two");
        home.write("new.txt", "new");
        home.write("build/out", "ignored");
        home.write(".git/info/exclude", "secret\n");
        home.write("secret", "ignored too");
        // An index in two files.
        home.git(&["update-index", "--split-index"]);
        let look = ["status", "--porcelain"];
        let (before, objects) = (home.git(&look), home.git(&["count-objects"]));
        let scratch = home.scratch();
        let commit = scratch.snapshot("pc").unwrap().unwrap();
        assert_eq!(home.git(&look), before);
        assert_eq!(home.git(&["count-objects"]), objects);
        let files = Fixture::files(&scratch, &commit);
        assert_eq!(files, [".gitignore", "a.txt", "new.txt"]);
        let show = |what: &str| scratch.git(&["log", "-1", what, &commit], &[]).unwrap();
        assert_eq!(
            show("--format=%s").trim(),
            "Uncommitted changes in ~/src/t on pc"
        );
        assert_eq!(show("--format=%P"), home.git(&["log", "-1", "--format=%H"]));
        let text = scratch.git(&["show", &format!("{commit}:a.txt")], &[]);
        assert_eq!(text.unwrap(), "two");
        let url = home.dir.join("box.git").display().to_string();
        home.push(&scratch, &url, &commit);
        drop(scratch);
        assert!(!home.dir.join("scratch").exists());
    }
}

/// A submodule that is not checked out, or that a sparse checkout leaves
/// out, is no change, and one that moved is.
#[test]
fn keeps_submodules_as_they_are() {
    let Some(home) = Fixture::new("modules", &[]) else {
        return;
    };
    let head = home.git(&["rev-parse", "HEAD"]);
    for path in ["absent", "out/side", "gone"] {
        let entry = format!("160000,{},{path}", head.trim());
        home.git(&["update-index", "--add", "--cacheinfo", &entry]);
        fs::create_dir_all(home.repo.path.join(path)).unwrap();
    }
    home.git(&["commit", "-q", "-m", "modules"]);
    assert_eq!(home.scratch().snapshot("pc").unwrap(), None);
    home.git(&["config", "core.sparseCheckout", "true"]);
    home.git(&["update-index", "--skip-worktree", "out/side", "a.txt"]);
    fs::remove_dir_all(home.repo.path.join("out")).unwrap();
    fs::remove_file(home.repo.path.join("a.txt")).unwrap();
    assert_eq!(home.scratch().snapshot("pc").unwrap(), None);
    fs::remove_dir(home.repo.path.join("gone")).unwrap();
    let scratch = home.scratch();
    let commit = scratch.snapshot("pc").unwrap().unwrap();
    let files = [".gitignore", "a.txt", "absent", "out/side"];
    assert_eq!(Fixture::files(&scratch, &commit), files);
}
