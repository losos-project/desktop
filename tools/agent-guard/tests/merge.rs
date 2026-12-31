//! Merges with conflicts, as `tools/agent/merge/start` leaves them.

use std::path::PathBuf;
use std::process::Command;

use agent_guard::{Merge, Outcome};

/// A repository whose one commit has conflicts, removed when the test ends.
struct Repository(PathBuf);

impl Repository {
    fn new(name: &str, message: &str, files: &[(&str, &str)]) -> Self {
        let folder =
            std::env::temp_dir().join(format!("agent-merge-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let repository = Self(folder);
        repository.git(&["init", "--quiet"]);
        for (path, text) in files {
            repository.write(path, text);
        }
        let who = ["-c", "user.name=a", "-c", "user.email=a@example.org"];
        let commit = [
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--message",
            message,
        ];
        repository.git(&[&who[..], &commit].concat());
        repository
    }

    fn git(&self, arguments: &[&str]) {
        let mut git = Command::new("git");
        let status = git.arg("-C").arg(&self.0).args(arguments).status();
        assert!(status.unwrap().success());
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.0.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
        self.git(&["add", "--all"]);
    }

    /// What is said once this file is so.
    fn after(&self, path: &str, text: &str) -> Vec<String> {
        self.write(path, text);
        match Merge::staged(self.0.to_str().unwrap()).unwrap().outcome() {
            Outcome::Passed(_) => Vec::new(),
            Outcome::Refused(reasons) => reasons,
        }
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Not written out, so that this file has no line that is a mark.
fn conflict(ours: &str, theirs: &str) -> String {
    let (start, end) = ("<".repeat(7), ">".repeat(7));
    format!("{start} the-pull-request\n{ours}=======\n{theirs}{end} the-main-branch\n")
}

#[test]
fn ordinary_code_may_be_written_anew() {
    let text = format!("fn a() {{\n{}}}\n", conflict("one();\n", "two();\n"));
    let repository = Repository::new("code", "a", &[("src/a.rs", &text)]);
    let nothing: [String; 0] = [];
    assert_eq!(
        repository.after("src/a.rs", "fn a() {\nboth();\n}\n"),
        nothing
    );
}

#[test]
fn a_conflict_that_is_left_is_refused() {
    let text = conflict("one\n", "two\n");
    let repository = Repository::new("left", "a", &[("src/a.rs", &text), ("src/b.rs", "b\n")]);
    let left = ["`src/a.rs` still has a conflict"];
    assert_eq!(repository.after("src/b.rs", "c\n"), left);
    for text in ["one\n=======\ntwo\n", &text.replace("=======\n", "")] {
        assert_eq!(repository.after("src/a.rs", text), left, "{text}");
    }
}

#[test]
fn of_ci_the_agent_may_only_choose_lines() {
    let ci = ".github/workflows/ci.yml";
    let first = conflict("- one\n", "- two\n");
    let text = format!(
        "on: push\n{first}jobs:\n{first}{}end\n",
        conflict("", "- check\n")
    );
    let repository = Repository::new("choose", "a", &[(ci, &text)]);
    let nothing: [String; 0] = [];
    for chosen in [
        "on: push\n- one\n- two\njobs:\n- two\n- check\nend\n",
        "on: push\n- two\n- one\njobs:\nend\n",
    ] {
        assert_eq!(repository.after(ci, chosen), nothing, "{chosen}");
    }
    let refused = [format!(
        "`{ci}` is part of CI, and this is more than a choice between the two sides' lines"
    )];
    for more in [
        // A line of its own, one outside the conflicts, one twice, and one
        // that is gone.
        "on: push\n- one\n- three\njobs:\n- two\nend\n",
        "on: pull_request_target\n- one\njobs:\n- two\nend\n",
        "on: push\n- one\n- one\njobs:\n- two\nend\n",
        "- one\njobs:\n- two\nend\n",
        "on: push\n- one\njobs:\n- two\nend\n- two\n",
    ] {
        assert_eq!(repository.after(ci, more), refused, "{more}");
    }
}

#[test]
fn what_is_not_in_conflict_is_as_in_any_patch() {
    let ci = ".github/workflows/ci.yml";
    let text = conflict("one\n", "two\n");
    let repository = Repository::new("other", "a", &[("src/a.rs", &text), (ci, "on: push\n")]);
    repository.write("src/a.rs", "two\n");
    let refused = [format!("`{ci}` is part of CI")];
    assert_eq!(repository.after(ci, "on: pull_request\n"), refused);
}

#[test]
fn a_removed_file_that_only_people_change_is_for_a_person() {
    let ci = ".github/workflows/ci.yml";
    let message = format!("a\n\nWithout marks:\n{ci}\nsrc/a.rs");
    let repository = Repository::new(
        "removed",
        &message,
        &[("src/a.rs", "a\n"), (ci, "on: push\n")],
    );
    let refused = [format!(
        "`{ci}` is part of CI, changed on one side, and moved or removed on the other"
    )];
    assert_eq!(repository.after("src/a.rs", "b\n"), refused);
}
