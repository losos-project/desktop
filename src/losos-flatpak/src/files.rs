//! The files named on the command line, which the machine cannot see.
//!
//! `flatpak install app.flatpakref` names a file on the host. What such a
//! command can read from a file (an app's reference, a remote's description,
//! an app in one file) goes along, and the argument becomes its path there.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::{Tag, Token};

/// A command line, and the files of the host's that go with it.
#[derive(Debug, Eq, PartialEq)]
pub struct Files {
    /// The arguments as the machine is given them.
    pub args: Vec<String>,
    /// The files on the host, in the order they are sent.
    pub local: Vec<PathBuf>,
}

impl Files {
    /// Finds the files in `args`.
    #[must_use]
    pub fn pick(args: Vec<String>, token: &Token) -> Files {
        let mut local = Vec::new();
        let args = args
            .into_iter()
            .map(|arg| {
                let path = PathBuf::from(&arg);
                let Some(name) = Self::name(&path).filter(|_| path.is_file()) else {
                    return arg;
                };
                let there = Self::place(token, local.len()).join(name);
                local.push(path);
                there.display().to_string()
            })
            .collect();
        Files { args, local }
    }

    /// The directory the file numbered `index` has to itself in the machine,
    /// so two files of one name can both go.
    #[must_use]
    pub fn place(token: &Token, index: usize) -> PathBuf {
        PathBuf::from(token.directory()).join(index.to_string())
    }

    /// The file's name, if it is of a kind `flatpak` installs from.
    fn name(path: &Path) -> Option<String> {
        let kind = path.extension()?.to_str()?;
        ["flatpak", "flatpakref", "flatpakrepo"]
            .contains(&kind)
            .then(|| path.file_name()?.to_str().map(str::to_owned))?
    }

    /// Sends each file: its name, then its contents.
    ///
    /// # Errors
    /// A file that cannot be read, or the connection.
    pub fn send(&self, out: &mut impl Write) -> io::Result<()> {
        let mut piece = vec![0u8; 256 * 1024];
        for path in &self.local {
            let name = Self::name(path).unwrap_or_default();
            Tag::File.send(out, name.as_bytes())?;
            let mut file = File::open(path)?;
            loop {
                let read = file.read(&mut piece)?;
                if read == 0 {
                    break;
                }
                Tag::FileData.send(out, &piece[..read])?;
            }
        }
        Ok(())
    }
}
