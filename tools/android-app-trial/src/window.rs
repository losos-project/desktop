//! An app's window on the desktop, and whether it shows anything.

use std::process::Command;

use crate::{Failure, program::Program};

pub struct Window {
    id: String,
}

impl Window {
    /// The window `android-app-support run` opened for `package`.
    pub fn of(package: &str) -> Option<Self> {
        let class = format!("^android\\.{}$", package.replace('.', "\\."));
        let args = ["search", "--onlyvisible", "--class", &class];
        let ids = Program::text(Command::new("xdotool").args(args)).ok()?;
        let id = ids.lines().next().filter(|id| !id.is_empty())?;
        Some(Self { id: id.to_owned() })
    }

    /// Whether anything is drawn in it.
    pub fn drawn(&self) -> bool {
        let args = ["-window", &self.id, "-depth", "8", "ppm:-"];
        // The window may close between the two programs.
        Program::output(Command::new("import").args(args)).is_ok_and(|ppm| Self::has_picture(&ppm))
    }

    /// Keeps the whole screen as a picture.
    pub fn keep(file: &std::path::Path) -> Result<(), Failure> {
        let mut import = Command::new("import");
        Program::output(import.args(["-window", "root", "-resize", "50%"]).arg(file)).map(drop)
    }

    /// Something other than one colour, on at least one pixel in a thousand,
    /// as tools/app-trial counts it. Pixels near the edges don't count: a line
    /// there made an empty window pass. The picture is a PPM: three lines of
    /// text, the second its size, then the pixels.
    fn has_picture(ppm: &[u8]) -> bool {
        let mut parts = ppm.splitn(4, |byte| *byte == b'\n');
        let (Some(_), Some(size), Some(_), Some(pixels)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return false;
        };
        let mut sizes = size.split(|byte| *byte == b' ').map(Self::number);
        let (Some(Some(width)), Some(Some(height))) = (sizes.next(), sizes.next()) else {
            return false;
        };
        let (pixels, _) = pixels.as_chunks::<3>();
        let inner = |length: usize| length / 50..length - length / 50;
        let mut sorted: Vec<_> = pixels
            .chunks(width.max(1))
            .take(inner(height).end)
            .skip(inner(height).start)
            .filter_map(|row| row.get(inner(width)))
            .flatten()
            .collect();
        sorted.sort_unstable();
        let most = sorted.chunk_by(PartialEq::eq).map(<[_]>::len).max();
        (sorted.len() - most.unwrap_or(0)) * 1000 >= sorted.len().max(1)
    }

    fn number(digits: &[u8]) -> Option<usize> {
        str::from_utf8(digits).ok()?.parse().ok()
    }
}

#[cfg(test)]
mod tests;
