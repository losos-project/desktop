//! A patch as git tells it, once it is staged.

use std::process::Command;

use crate::marks::Mark;

/// One path the patch touches.
#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    path: String,
    /// The path's kind and rights before and after, as git writes them.
    /// `000000` is a path that is not there.
    before: String,
    after: String,
}

impl Change {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn kinds(&self) -> (&str, &str) {
        (&self.before, &self.after)
    }
}

/// Reads them from a repository that has the patch in its index.
pub struct Staged<'a>(&'a str);

impl<'a> Staged<'a> {
    pub fn of(repository: &'a str) -> Self {
        Self(repository)
    }

    fn git(&self, arguments: &[&str]) -> Result<Vec<u8>, String> {
        let diff = ["diff", "--cached", "--no-renames", "--no-ext-diff"];
        let plain = ["--no-textconv", "--no-color"];
        self.run(&[&diff[..], &plain, arguments, &["HEAD"]].concat())
    }

    fn run(&self, arguments: &[&str]) -> Result<Vec<u8>, String> {
        let output = Command::new("git")
            .args(["-C", self.0, "-c", "core.quotePath=false"])
            .args(arguments)
            .output()
            .map_err(|error| format!("git: {error}"))?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(String::from_utf8_lossy(&output.stderr).into_owned())
        }
    }

    pub fn changes(&self) -> Result<Vec<Change>, String> {
        let raw = self.git(&["--raw", "-z", "--abbrev=40"])?;
        let raw = String::from_utf8_lossy(&raw).into_owned();
        // `:before after hash hash status`, then the path, each ended by NUL.
        let mut fields = raw.split_terminator('\0');
        let mut changes = Vec::new();
        while let (Some(kinds), Some(path)) = (fields.next(), fields.next()) {
            let mut kinds = kinds.trim_start_matches(':').split(' ');
            let mut kind = || kinds.next().unwrap_or_default().to_owned();
            changes.push(Change {
                path: path.to_owned(),
                before: kind(),
                after: kind(),
            });
        }
        Ok(changes)
    }

    /// The patch itself, without the lines around what changed.
    pub fn text(&self) -> Result<String, String> {
        let text = self.git(&["--unified=0"])?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    }

    /// The files that have a conflict's marks in HEAD.
    pub fn marked(&self) -> Result<Vec<String>, String> {
        let mark = format!("^{}(:|$)", Mark::Start.text());
        let grep = [
            "grep",
            "--name-only",
            "--null",
            "--text",
            "--extended-regexp",
        ];
        // It fails when it finds nothing.
        let found = self.run(&[&grep[..], &["-e", &mark, "HEAD"]].concat());
        let found = found.or_else(|error| {
            if error.is_empty() {
                Ok(Vec::new())
            } else {
                Err(error)
            }
        })?;
        let found = String::from_utf8_lossy(&found).into_owned();
        let paths = found.split_terminator('\0');
        Ok(paths
            .filter_map(|path| path.strip_prefix("HEAD:"))
            .map(str::to_owned)
            .collect())
    }

    /// The files in conflict without marks, which HEAD's message lists.
    pub fn unmarked(&self) -> Result<Vec<String>, String> {
        let message = self.run(&["show", "--no-patch", "--format=%B", "HEAD"])?;
        let message = String::from_utf8_lossy(&message).into_owned();
        let list = message
            .split_once("Without marks:\n")
            .map_or("", |(_, list)| list);
        Ok(list
            .lines()
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// A file as it is in HEAD.
    pub fn before(&self, path: &str) -> Result<String, String> {
        let file = self.run(&["cat-file", "blob", &format!("HEAD:{path}")])?;
        Ok(String::from_utf8_lossy(&file).into_owned())
    }

    /// A file as it is staged, if it is still there.
    pub fn after(&self, path: &str) -> Result<Option<String>, String> {
        let there = self.run(&["ls-files", "--", &format!(":(literal){path}")])?;
        if there.is_empty() {
            return Ok(None);
        }
        let file = self.run(&["cat-file", "blob", &format!(":{path}")])?;
        Ok(Some(String::from_utf8_lossy(&file).into_owned()))
    }
}
