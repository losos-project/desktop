use std::fs;

use crate::{found::Found, laptop::Laptop};

#[test]
fn each_laptop_is_looked_up_once() {
    let folder = std::env::temp_dir().join(format!("losos-notch-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let laptop = |model| {
        let said = format!(r#"{{"Chassis":"laptop","HardwareModel":"{model}"}}"#);
        Laptop::read(said.as_bytes()).unwrap().unwrap()
    };
    let found = Found::in_folder(&folder);
    assert!(!found.is_for(&laptop("One")));
    found.keep(&laptop("One"), 118).unwrap();
    assert!(found.is_for(&laptop("One")));
    assert!(!found.is_for(&laptop("Two")));
    assert_eq!(fs::read_to_string(folder.join("width")).unwrap(), "118");
    fs::remove_dir_all(folder).unwrap();
}
