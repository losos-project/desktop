//! A patch as git tells it, once it is staged.

use std::process::Command;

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
        let output = Command::new("git")
            .args([
                "-C",
                self.0,
                "-c",
                "core.quotePath=false",
                "diff",
                "--cached",
            ])
            .args([
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
            ])
            .args(arguments)
            .arg("HEAD")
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
}
