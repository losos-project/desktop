//! What the command line asks for.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use miette::{Result, miette};

use crate::hold::Hold;
use crate::run::Run;
use crate::version::Version;

/// One of the program's three jobs.
#[derive(Debug)]
pub enum Call {
    Hold(Hold),
    Run(Run),
    Failed,
}

impl Call {
    pub fn parse(mut words: impl Iterator<Item = OsString>) -> Result<Self> {
        match words.next().as_deref().and_then(OsStr::to_str) {
            Some("hold") => Self::hold(words),
            Some("run") => Self::run(words),
            Some("failed") => Ok(Self::Failed),
            _ => Err(Self::usage("nothing to do")),
        }
    }

    fn hold(mut words: impl Iterator<Item = OsString>) -> Result<Self> {
        let (mut image, mut glibc) = (None, None);
        while let Some(word) = words.next() {
            match word.to_str() {
                Some("--image") => image = words.next().map(PathBuf::from),
                Some("--glibc") => glibc = words.next(),
                _ => return Err(Self::usage(&word.to_string_lossy())),
            }
        }
        let image = image.ok_or_else(|| Self::usage("no --image"))?;
        let glibc = glibc.ok_or_else(|| Self::usage("no --glibc"))?;
        let glibc = Version::parse(&glibc.to_string_lossy());
        Ok(Self::Hold(Hold::new(image, glibc)))
    }

    fn run(mut words: impl Iterator<Item = OsString>) -> Result<Self> {
        let (mut image, mut watch, mut root) = (None, false, false);
        loop {
            let word = words.next().ok_or_else(|| Self::usage("no program"))?;
            match word.to_str() {
                Some("--image") => image = words.next().map(PathBuf::from),
                Some("--watch") => watch = true,
                Some("--as-root") => root = true,
                _ => {
                    let image = image.ok_or_else(|| Self::usage("no --image"))?;
                    let run = Run::new(image, word, words.collect());
                    return Ok(Self::Run(run.watched(watch).even_root(root)));
                }
            }
        }
    }

    fn usage(why: &str) -> miette::Report {
        miette!(
            "{why}\nusage: losos-derisk hold --image <package> --glibc <version>\n       \
             losos-derisk run [--watch] [--as-root] --image <package> <program> [<argument>...]\n       \
             losos-derisk failed"
        )
    }
}

#[cfg(test)]
mod tests;
