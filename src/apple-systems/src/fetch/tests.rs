use super::*;
use crate::system::System;

#[test]
fn a_file_that_arrived_wrong_goes() {
    let folder = std::env::temp_dir().join(format!("apple-systems-fetch-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let firmware = Firmware::of(System::Ios);
    let fetch = Fetch::new(firmware, &folder);
    let member = firmware.members()[0];
    let whole = folder.join(member.file_name());
    let part = folder.join("tree.part");
    fs::write(&part, "123456789").unwrap();
    let right = Entry::stored(9, 0xCBF4_3926);
    fetch.finish(member, right, &part).unwrap();
    assert_eq!(fs::read(whole).unwrap(), b"123456789");
    assert!(!part.exists());

    fs::write(&part, "123456789").unwrap();
    let wrong = Entry::stored(9, 1);
    assert!(fetch.finish(member, wrong, &part).is_err());
    assert!(!part.exists());
    fs::remove_dir_all(folder).unwrap();
}
