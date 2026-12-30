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
    /// as tools/app-trial counts it. The picture is a PPM: three lines of
    /// text, then the pixels.
    fn has_picture(ppm: &[u8]) -> bool {
        let header = ppm.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
        let Some((end, _)) = header.take(3).last() else {
            return false;
        };
        let (pixels, _) = ppm[end + 1..].as_chunks::<3>();
        let mut sorted = pixels.to_vec();
        sorted.sort_unstable();
        let most = sorted.chunk_by(PartialEq::eq).map(<[_]>::len).max();
        (pixels.len() - most.unwrap_or(0)) * 1000 >= pixels.len().max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_colour_is_no_picture() {
        let mut ppm = b"P6\n40 25\n255\n".to_vec();
        ppm.extend([7; 3000]);
        assert!(!Window::has_picture(&ppm));
        let end = ppm.len();
        ppm[end - 1] = 9;
        assert!(Window::has_picture(&ppm));
        assert!(!Window::has_picture(b""));
    }
}
