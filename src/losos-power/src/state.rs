//! What `battery` changed, remembered in a file until `ac` puts it back.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::Plane;

/// Where the settings `battery` changed are remembered, under the root.
pub const STATE: &str = "run/losos-power/state";

pub(crate) fn state_file(root: &Path) -> PathBuf {
    root.join(STATE)
}

/// Whether `battery` has run and `ac` has not undone it.
#[must_use]
pub fn active(root: &Path) -> bool {
    state_file(root).is_file()
}

/// What `battery` sets back, one line each, tab separated.
pub(crate) enum Saved {
    /// A file and what it held.
    Knob(PathBuf, String),
    /// An Intel voltage plane that was given an offset.
    Plane(Plane),
    /// An amdgpu overdrive file that was given one.
    Amdgpu(PathBuf),
    /// `ryzenadj` was run.
    Ryzenadj(PathBuf),
}

impl Saved {
    fn line(&self) -> String {
        match self {
            Saved::Knob(file, value) => format!("knob\t{}\t{value}", file.display()),
            Saved::Plane(plane) => format!("plane\t{}", *plane as u8),
            Saved::Amdgpu(file) => format!("amdgpu\t{}", file.display()),
            Saved::Ryzenadj(path) => format!("ryzenadj\t{}", path.display()),
        }
    }

    pub(crate) fn parse(line: &str) -> Option<Saved> {
        let mut parts = line.splitn(3, '\t');
        let kind = parts.next()?;
        let first = parts.next()?;
        Some(match kind {
            "knob" => Saved::Knob(PathBuf::from(first), parts.next()?.to_owned()),
            "plane" => Saved::Plane(Plane::from_index(first)?),
            "amdgpu" => Saved::Amdgpu(PathBuf::from(first)),
            "ryzenadj" => Saved::Ryzenadj(PathBuf::from(first)),
            _ => return None,
        })
    }
}

pub(crate) fn write_state(root: &Path, saved: &[Saved]) -> io::Result<()> {
    let file = state_file(root);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut text = saved.iter().map(Saved::line).collect::<Vec<_>>().join("\n");
    text.push('\n');
    fs::write(file, text)
}
