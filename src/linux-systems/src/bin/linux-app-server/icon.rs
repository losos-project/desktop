//! Apps' icons, as PNGs that the PC can show.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::os::Os;

/// Where icons are found and drawings are kept as pictures.
pub struct Icons {
    folders: Vec<PathBuf>,
    drawn: PathBuf,
}

impl Icons {
    pub fn here() -> Self {
        Self {
            folders: Os::data_folders(),
            drawn: Os::home().join(".cache/linux-app-server"),
        }
    }

    /// The sizes to look for, best first: 128 pixels, which is what the app
    /// grid draws, at twice its scale, then others.
    const fn sizes() -> [&'static str; 9] {
        [
            "256x256", "128x128", "scalable", "192x192", "512x512", "96x96", "72x72", "64x64",
            "48x48",
        ]
    }

    /// The icon that an entry names, by its file or as a theme's.
    pub fn png(&self, name: &str) -> Option<Vec<u8>> {
        let file = if name.starts_with('/') {
            Some(PathBuf::from(name))
        } else {
            self.find(name)
        }?;
        let picture = if file.extension()? == "png" {
            file
        } else {
            self.draw(&file)?
        };
        let png = fs::read(picture).ok()?;
        png.starts_with(b"\x89PNG\r\n\x1a\n").then_some(png)
    }

    fn find(&self, name: &str) -> Option<PathBuf> {
        // Some name the file's ending, which a theme does not.
        let stem = name
            .strip_suffix(".png")
            .or_else(|| name.strip_suffix(".svg"))
            .unwrap_or(name);
        let themes = ["hicolor", "Adwaita", "Yaru", "breeze"];
        let in_themes = themes.iter().flat_map(|theme| {
            Self::sizes()
                .into_iter()
                .map(move |size| format!("icons/{theme}/{size}/apps"))
        });
        in_themes
            .chain(["pixmaps".to_owned(), "icons".to_owned()])
            .flat_map(|place| {
                let files = move |folder: &PathBuf| {
                    ["png", "svg"].map(|end| folder.join(&place).join(format!("{stem}.{end}")))
                };
                self.folders.iter().flat_map(files).collect::<Vec<_>>()
            })
            .find(|file| file.is_file())
    }

    /// A drawing as a picture, drawn once and again when it has changed.
    fn draw(&self, drawing: &Path) -> Option<PathBuf> {
        if drawing.extension()? != "svg" {
            return None;
        }
        let name = drawing.to_str()?.replace('/', "_");
        let picture = self.drawn.join(name).with_extension("png");
        let changed = |file: &Path| fs::metadata(file).and_then(|file| file.modified()).ok();
        if changed(&picture).is_some_and(|at| Some(at) >= changed(drawing)) {
            return Some(picture);
        }
        fs::create_dir_all(&self.drawn).ok()?;
        let drawn = Command::new("rsvg-convert")
            .args(["--width", "256", "--height", "256", "--keep-aspect-ratio"])
            .arg("--output")
            .arg(&picture)
            .arg(drawing)
            .stdin(Stdio::null())
            .status();
        drawn.ok()?.success().then_some(picture)
    }
}

#[cfg(test)]
mod tests;
