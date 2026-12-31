use super::*;

/// A document of one folder, open in another.
struct Open {
    folder: PathBuf,
    copy: Copy,
}

impl Open {
    fn new(test: &str) -> Self {
        let name = format!("losos-router-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(folder.join("there")).unwrap();
        let here = folder.join("Report.docx");
        fs::write(&here, "one").unwrap();
        let copy = Copy::put(&here, &folder.join("there/Report.docx")).unwrap();
        Self { folder, copy }
    }

    fn look(&mut self) -> Seen {
        self.copy.look("Ubuntu").unwrap()
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.folder.join(name)).unwrap()
    }

    fn save(&self, name: &str, text: &str) {
        fs::write(self.folder.join(name), text).unwrap();
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn what_is_saved_there_comes_back_once_it_is_whole() {
    let mut open = Open::new("saved");
    assert_eq!(open.look(), Seen::Same);
    // As a program does that writes a new file in the old one's place.
    fs::remove_file(open.folder.join("there/Report.docx")).unwrap();
    assert_eq!(open.look(), Seen::Changing);
    open.save("there/Report.docx", "half");
    assert_eq!(open.look(), Seen::Changing);
    open.save("there/Report.docx", "the whole");
    assert_eq!(open.look(), Seen::Changing);
    assert_eq!(open.read("Report.docx"), "one");
    assert_eq!(open.look(), Seen::Brought);
    assert_eq!(open.read("Report.docx"), "the whole");
    assert_eq!(open.look(), Seen::Same);
}

#[test]
fn two_changed_files_are_both_kept() {
    let mut open = Open::new("both");
    open.save("Report.docx", "changed here");
    open.save("there/Report.docx", "changed there");
    assert_eq!(open.look(), Seen::Changing);
    let beside = open.folder.join("Report (from Ubuntu).docx");
    assert_eq!(open.look(), Seen::BroughtBeside(beside));
    assert_eq!(open.read("Report.docx"), "changed here");
    assert_eq!(open.read("Report (from Ubuntu).docx"), "changed there");
    // From then on that one is the document.
    open.save("there/Report.docx", "changed there again");
    assert_eq!(open.look(), Seen::Changing);
    assert_eq!(open.look(), Seen::Brought);
    assert_eq!(
        open.read("Report (from Ubuntu).docx"),
        "changed there again"
    );
    assert_eq!(open.read("Report.docx"), "changed here");
}
