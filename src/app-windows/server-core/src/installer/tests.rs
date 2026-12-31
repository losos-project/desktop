use super::*;

/// A folder with these files, each with what is in it.
struct Disc(PathBuf);

impl Disc {
    fn new(test: &str, files: &[(&str, &str)]) -> Self {
        let name = format!("app-server-installer-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        for (file, text) in files {
            let path = folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Self(folder)
    }

    fn starts(&self) -> Option<String> {
        let program = Installer::of(&self.0)?;
        let program = program.strip_prefix(&self.0).unwrap();
        Some(program.to_str().unwrap().to_owned())
    }
}

impl Drop for Disc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_disc_says_what_starts() {
    let about = "[AutoRun]\r\nicon=a.ico\r\nOpen = .\\bin\\start.exe /auto\r\n";
    let files = [("AUTORUN.INF", about), ("bin/start.exe", ""), ("x.exe", "")];
    let disc = Disc::new("says", &files);
    assert_eq!(disc.starts().as_deref(), Some("bin/start.exe"));
}

#[test]
fn a_disc_names_nothing_outside_itself() {
    for (test, open) in [("up", "..\\a.exe"), ("drive", "C:\\Windows\\a.exe")] {
        let about = format!("[autorun]\nopen={open}\n");
        let disc = Disc::new(test, &[("autorun.inf", &about), ("Setup.exe", "")]);
        assert_eq!(disc.starts().as_deref(), Some("Setup.exe"));
    }
}

#[test]
fn an_archive_has_it_in_a_folder_of_its_own() {
    let files = [("tool-1.2/Tool.msi", ""), ("tool-1.2/readme.txt", "")];
    let disc = Disc::new("inner", &files);
    assert_eq!(disc.starts().as_deref(), Some("tool-1.2/Tool.msi"));
}

#[test]
fn the_person_tells_one_of_several() {
    let disc = Disc::new("several", &[("a.exe", ""), ("b.exe", "")]);
    assert_eq!(disc.starts(), None);
}
