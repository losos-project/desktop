//! What a drive's unit leaves for the person who asked for the drive.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use losos_files::{Blocks, Listed, Plug, Record, State};

/// A folder of its own for a test's records, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("losos-files-{test}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn record(&self) -> Record {
        Record::under(&self.0, "sda1").unwrap()
    }

    /// What a drive's record says while the machine is given it.
    fn opening() -> State {
        let blocks = Blocks::read(include_bytes!("lsblk.json")).unwrap();
        let drives = blocks.drives(Path::new("/nonexistent"));
        State::Opening(Plug::with_serial(&drives[0], "S1"))
    }

    /// What is in it, which is all that Files looks at.
    fn names(&self) -> Vec<OsString> {
        let entries = std::fs::read_dir(&self.0).unwrap();
        entries.map(|entry| entry.unwrap().file_name()).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_record_is_written_read_and_forgotten() {
    let (folder, state) = (Folder::new("record"), Folder::opening());
    let record = folder.record();
    assert_eq!(record.read(), None);
    record.write(&state).unwrap();
    assert_eq!(record.read(), Some(state));
    assert!(record.is_open(&[]));
    record.remove().unwrap();
    record.remove().unwrap();
    assert_eq!(record.read(), None);
}

#[test]
fn a_drive_that_failed_is_still_the_machines_to_give_back() {
    let (folder, state, asked) = (
        Folder::new("failed"),
        Folder::opening(),
        SystemTime::UNIX_EPOCH,
    );
    let record = folder.record();
    record.write(&state).unwrap();
    record.fail("Windows cannot be read").unwrap();
    assert_eq!(record.read(), Some(state));
    record.remove().unwrap();
    assert!(!record.is_open(&[]));
    assert_eq!(folder.names(), ["sda1.failed"]);
    assert_eq!(
        record.failure(asked).as_deref(),
        Some("Windows cannot be read")
    );
    // Not why an attempt after it failed, such as a password not given.
    let later = SystemTime::now() + Duration::from_secs(60);
    assert_eq!(record.failure(later), None);
    record.retry().unwrap();
    assert_eq!(record.failure(asked), None);
}

#[test]
fn a_drive_that_waits_for_its_password_is_offered() {
    let folder = Folder::new("locked");
    let (record, locked) = (
        folder.record(),
        State::Locked(Folder::opening().plug().clone()),
    );
    record.write(&locked).unwrap();
    let waits = Listed::read("\tcrypto_LUKS\t512\tsdd\tS1\n");
    assert!(!record.is_open(&waits));
    assert_eq!(record.read(), Some(locked));
}

#[test]
fn a_drive_is_not_offered_from_the_moment_it_is_unlocked() {
    let folder = Folder::new("unlocked");
    let record = folder.record();
    let locked = State::Locked(Folder::opening().plug().clone());
    record.write(&locked).unwrap();
    let other = Listed::read("Diary\text4\t512\tdm-0\tS2\n");
    assert!(!record.is_open(&other));
    let unlocked = Listed::read("Diary\text4\t512\tdm-0\tS1\n");
    assert!(record.is_open(&unlocked));
}

#[test]
fn a_record_is_only_ever_in_its_folder() {
    for device in ["", "..", "../sda1", "a/b", "sda 1"] {
        assert!(
            Record::under(Path::new("/run/x"), device).is_err(),
            "{device:?}"
        );
    }
}
