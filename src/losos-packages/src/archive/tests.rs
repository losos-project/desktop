use std::{fs, path::PathBuf};

use losos_package_kinds::System;

use super::*;

/// An archive of some files, gone when the test is.
struct Sample {
    folder: PathBuf,
    archive: Option<File>,
}

impl Sample {
    /// None is packed where bsdtar and bwrap are missing.
    fn new(test: &str, files: &[&str]) -> Self {
        let name = format!("losos-packages-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        for file in files {
            let path = folder.join("in").join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("this is {file}")).unwrap();
        }
        let archive = folder.join("archive");
        let packed = Command::new("bsdtar")
            .arg("-cJf")
            .arg(&archive)
            .arg("-C")
            .arg(folder.join("in"))
            .args(files)
            .status()
            .is_ok_and(|status| status.success());
        let works = packed
            && Command::new("bwrap")
                .args(["--ro-bind", "/", "/", "true"])
                .status()
                .is_ok_and(|status| status.success());
        if !works {
            eprintln!("no archives here");
        }
        Self {
            archive: works.then(|| File::open(archive).unwrap()),
            folder,
        }
    }
}

impl Drop for Sample {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn an_archive_is_for_the_system_of_its_package() {
    let sample = Sample::new("deb", &["README", "tool-1/tool [1]_amd64.deb"]);
    let Some(archive) = &sample.archive else {
        return;
    };
    let holds = Holds::For(System::Ubuntu);
    assert_eq!(Archive::kind(archive).unwrap(), Kind::Archive(holds));
    let to = sample.folder.join("to");
    let name = Archive::new(archive).unpack(holds, File::create(&to).unwrap());
    assert_eq!(name.unwrap(), "tool [1]_amd64.deb");
    let whole = fs::read_to_string(to).unwrap();
    assert_eq!(whole, "this is tool-1/tool [1]_amd64.deb");
}

#[test]
fn an_archive_of_pictures_is_no_package() {
    let sample = Sample::new("pictures", &["a.jpg", "b/c.jpg"]);
    if let Some(archive) = &sample.archive {
        assert_eq!(Archive::kind(archive).unwrap(), Kind::Unknown);
    }
}
