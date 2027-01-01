//! What kind of file something is, as desktops name it: its media type.

use std::{
    collections::HashMap,
    fs::{self, File},
    path::Path,
    process::{Command, Stdio},
};

use losos_package_kinds::Kind;
use losos_words::t;

use crate::places::Places;

/// The types that shared-mime-info knows.
#[derive(Clone, Debug, Default)]
pub struct Types {
    globs: Vec<Glob>,
    parents: HashMap<String, Vec<String>>,
    /// Other names for a type, and the one it has here.
    names: HashMap<String, String>,
}

/// How the names of a type's files look.
#[derive(Clone, Debug)]
struct Glob {
    weight: u32,
    pattern: String,
    kind: String,
}

impl Types {
    pub fn known(places: &Places) -> Self {
        let mut own = Self::default();
        for folder in places.data() {
            let read = |name: &str| {
                let text = fs::read_to_string(folder.join("mime").join(name));
                text.unwrap_or_default()
            };
            own.globs
                .extend(read("globs2").lines().filter_map(Glob::parse));
            for (child, parent) in read("subclasses").lines().filter_map(Self::pair) {
                own.parents.entry(child).or_default().push(parent);
            }
            own.names
                .extend(read("aliases").lines().filter_map(Self::pair));
        }
        own
    }

    fn pair(line: &str) -> Option<(String, String)> {
        let (first, second) = line.split_once(' ')?;
        Some((first.to_owned(), second.to_owned()))
    }

    /// The type of what is at `path`.
    pub fn of(&self, path: &Path) -> Result<String, String> {
        let failed = |why| format!("{}: {why}", path.display());
        let about = fs::metadata(path).map_err(failed)?;
        if about.is_dir() {
            return Ok("inode/directory".to_owned());
        }
        if !about.is_file() {
            return Err(t!("%{file} is no file", file = path.display()));
        }
        let file = File::open(path).map_err(failed)?;
        // What a package is called says nothing sure.
        let package = Kind::of(&file).map_err(failed)?.media_type();
        if let Some(package) = package {
            return Ok(package.to_owned());
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // `file` takes Markdown for plain text and knows few others by more.
        let kind = self.named(&name).unwrap_or_else(|| Self::looked_at(path));
        let package = Self::is_packed(&kind).then(|| Self::packed(path)).flatten();
        Ok(package.unwrap_or_else(|| self.main_name(&kind).to_owned()))
    }

    /// Whether such a file is an archive that `Kind` does not look into.
    fn is_packed(kind: &str) -> bool {
        let words = ["tar", "gzip", "bzip", "xz", "zstd", "7z", "rar"];
        let name = kind.strip_prefix("application/").unwrap_or_default();
        // As in `application/x-compressed-tar`, not `application/x-starcalc`.
        let mut parts = name.split(['-', '.', '+']);
        parts.any(|part| words.iter().any(|word| part.trim_end_matches('2') == *word))
    }

    /// The type of an archive with a package in it, which `losos-packages`
    /// knows.
    fn packed(path: &Path) -> Option<String> {
        let said = Command::new("losos-packages")
            .arg("type")
            .arg(path)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        let kind = String::from_utf8_lossy(&said.stdout).trim().to_owned();
        (said.status.success() && kind.contains('/')).then_some(kind)
    }

    /// The type of files that have such a name.
    pub fn named(&self, name: &str) -> Option<String> {
        let small = name.to_lowercase();
        let fits = |glob: &&Glob| glob.fits(name) || glob.fits(&small);
        let best = self.globs.iter().filter(fits);
        best.max_by_key(|glob| (glob.weight, glob.pattern.len()))
            .map(|glob| glob.kind.clone())
    }

    fn looked_at(path: &Path) -> String {
        let said = Command::new("file")
            .args(["--brief", "--dereference", "--mime-type", "--"])
            .arg(path)
            .stdin(Stdio::null())
            .output();
        let said = said.map_or_else(|_| Vec::new(), |said| said.stdout);
        let kind = String::from_utf8_lossy(&said).trim().to_owned();
        if kind.contains('/') {
            kind
        } else {
            "application/octet-stream".to_owned()
        }
    }

    pub fn main_name<'a>(&'a self, kind: &'a str) -> &'a str {
        self.names.get(kind).map_or(kind, String::as_str)
    }

    /// The type itself, then the ones it is a kind of, nearest first.
    pub fn line_of(&self, kind: &str) -> Vec<String> {
        let mut line = vec![self.main_name(kind).to_owned()];
        let mut next = 0;
        while let Some(one) = line.get(next).cloned() {
            let mut parents = self.parents.get(&one).cloned().unwrap_or_default();
            if one.starts_with("text/") {
                parents.push("text/plain".to_owned());
            }
            for parent in parents {
                if !line.contains(&parent) {
                    line.push(parent);
                }
            }
            next += 1;
        }
        line
    }
}

impl Glob {
    fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split(':');
        Some(Self {
            weight: fields.next()?.parse().ok()?,
            kind: fields.next()?.to_owned(),
            pattern: fields.next()?.to_owned(),
        })
    }

    /// Nearly all are an ending after a star. A few are whole names, and the
    /// ones with signs in the middle are for files nobody opens.
    fn fits(&self, name: &str) -> bool {
        match self.pattern.strip_prefix('*') {
            Some(ending) => name.len() > ending.len() && name.ends_with(ending),
            None => name == self.pattern,
        }
    }
}

#[cfg(test)]
mod tests;
