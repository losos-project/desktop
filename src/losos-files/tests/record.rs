//! What a drive's unit leaves for the person who asked for the drive.

use losos_files::{Record, State};
use std::path::Path;

#[test]
fn a_record_is_written_read_and_forgotten() {
    let dir = std::env::temp_dir().join(format!("losos-files-record-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let record = Record::under(&dir, "sda1").unwrap();
    assert_eq!(record.read(), None);
    record
        .write(&State::Failed("Windows cannot be read".into()))
        .unwrap();
    assert_eq!(
        record.read(),
        Some(State::Failed("Windows cannot be read".into()))
    );
    assert!(!record.is_open());
    record.remove().unwrap();
    record.remove().unwrap();
    assert_eq!(record.read(), None);
    std::fs::remove_dir_all(&dir).unwrap();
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
