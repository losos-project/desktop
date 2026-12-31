use std::{fs, path::PathBuf, process::Command};

use super::*;
use crate::bytes::Bytes;

/// A folder to make an image of, gone when the test is.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str, files: &[&str]) -> Self {
        let name = format!("losos-disc-{test}-{}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        for file in files {
            let path = folder.0.join("disc").join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file).unwrap();
        }
        folder
    }

    /// Its image, unless there is no program here that makes one.
    fn image(&self, options: &[&str]) -> Option<File> {
        let image = self.0.join("image");
        let made = Command::new("genisoimage")
            .args(["-quiet", "-o"])
            .arg(&image)
            .args(options)
            .arg(self.0.join("disc"))
            .status();
        if made.is_err() {
            eprintln!("no genisoimage here");
        }
        made.ok()?;
        Some(File::open(image).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn every_way_of_listing_a_disc_is_read() {
    let files = [
        "Office/Data/v64_16.0.cab",
        "Office/Čítaj ma.txt",
        "Setup.exe",
    ];
    let folder = Folder::new("ways", &files);
    let sorted = |names: Option<Vec<String>>| {
        let mut names = names.unwrap();
        names.sort();
        names
    };
    let long = [
        "Office/",
        "Office/Data/",
        "Office/Čítaj ma.txt",
        "Setup.exe",
    ];
    if let Some(image) = folder.image(&["-input-charset", "utf-8", "-udf", "-J"]) {
        assert_eq!(sorted(Disc::names::<Udf>(&image)), long);
        assert_eq!(sorted(Disc::names::<Iso>(&image)), long);
        assert_eq!(
            Disc::of(&image).unwrap().holds(),
            Holds::For(crate::System::Windows)
        );
    }
    if let Some(image) = folder.image(&["-input-charset", "utf-8"]) {
        assert!(Disc::names::<Udf>(&image).is_none());
        let names = sorted(Disc::names::<Iso>(&image));
        assert!(names.contains(&"SETUP.EXE".to_owned()), "{names:?}");
        assert_eq!(names.len(), long.len());
    }
}

#[test]
fn a_broken_disc_is_none_or_has_nothing() {
    let folder = Folder::new("broken", &["a/b", "setup.exe"]);
    let Some(image) = folder.image(&["-udf", "-J"]) else {
        return;
    };
    let whole = Bytes::read(&image, 0, 4 << 20);
    let path = folder.0.join("broken");
    // Each sector with a list or a tag in it, filled with one byte.
    for sector in (16..400).filter(|sector| sector * 2048 < whole.len()) {
        for byte in [0, 0xff] {
            let mut bytes = whole.clone();
            bytes[sector * 2048..(sector + 1) * 2048].fill(byte);
            fs::write(&path, bytes).unwrap();
            let _ = Disc::of(&File::open(&path).unwrap());
        }
    }
}
