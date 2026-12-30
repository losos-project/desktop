//! What an installed app's files say about memory.

use std::{fs, os::unix::fs::PermissionsExt as _, path::Path};

use miette::{IntoDiagnostic as _, Result, WrapErr as _};
use serde::{Deserialize, Serialize};

use crate::elf::Elf;

/// An app's facts: nothing in them depends on the allocator, so they stay
/// true until the app is updated.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct App {
    /// `app/<ID>/x86_64/<branch>`.
    name: String,
    /// The commit they were read from.
    commit: String,
    /// The runtime it names, such as `org.gnome.Platform/x86_64/51`.
    runtime: String,
    /// Whether it sets `LD_PRELOAD` itself, in its metadata or a script.
    preloads: bool,
    /// Its programs, and its libraries that have to do with memory.
    files: Vec<Elf>,
}

impl App {
    /// Reads the folder an app is deployed in.
    pub fn read(name: &str, commit: &str, folder: &Path) -> Result<Self> {
        let metadata = fs::read_to_string(folder.join("metadata"))
            .into_diagnostic()
            .wrap_err_with(|| format!("reading the metadata of {name}"))?;
        let value = |key: &str| {
            metadata
                .lines()
                .filter_map(|line| line.split_once('='))
                .find(|(found, _)| found.trim() == key)
                .map(|(_, value)| value.trim().to_owned())
        };
        let mut app = Self {
            name: name.to_owned(),
            commit: commit.to_owned(),
            runtime: value("runtime").unwrap_or_default(),
            preloads: value("LD_PRELOAD").is_some(),
            files: Vec::new(),
        };
        app.walk(&folder.join("files"), "");
        app.files.sort_by(|a, b| a.path().cmp(b.path()));
        Ok(app)
    }

    /// `app/<ID>/x86_64/<branch>`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The runtime it names.
    pub fn runtime(&self) -> &str {
        &self.runtime
    }

    /// Whether it sets `LD_PRELOAD` itself.
    pub fn preloads(&self) -> bool {
        self.preloads
    }

    /// Its programs, and its libraries that have to do with memory.
    pub fn files(&self) -> &[Elf] {
        &self.files
    }

    /// Whether the facts are of that commit.
    pub fn is_of(&self, commit: &str) -> bool {
        self.commit == commit
    }

    /// Reads every regular file under `folder`. One that cannot be read is
    /// not one the app could start.
    fn walk(&mut self, folder: &Path, within: &str) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = format!("{within}{}", entry.file_name().to_string_lossy());
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                self.walk(&entry.path(), &format!("{path}/"));
            } else if kind.is_file() {
                self.file(&entry.path(), &path);
            }
        }
    }

    fn file(&mut self, file: &Path, path: &str) {
        let Ok(kind) = Start::of(file) else {
            return;
        };
        match kind {
            Start::Elf => {
                if let Some(elf) = fs::read(file).ok().and_then(|data| Elf::read(path, &data))
                    && elf.matters()
                {
                    self.files.push(elf);
                }
            }
            Start::Script => {
                self.preloads |=
                    fs::read(file).is_ok_and(|text| text.windows(11).any(|w| w == b"LD_PRELOAD="));
            }
            Start::Other => {}
        }
    }
}

/// What a file is, by its first bytes.
enum Start {
    Elf,
    /// An executable script.
    Script,
    Other,
}

impl Start {
    fn of(file: &Path) -> std::io::Result<Self> {
        use std::io::Read as _;
        let mut first = Vec::with_capacity(4);
        let open = fs::File::open(file)?;
        let executable = open.metadata()?.permissions().mode() & 0o111 != 0;
        open.take(4).read_to_end(&mut first)?;
        Ok(match first.as_slice() {
            b"\x7fELF" => Self::Elf,
            [b'#', b'!', ..] if executable => Self::Script,
            _ => Self::Other,
        })
    }
}
