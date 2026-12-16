use std::path::Path;

use crate::{Label, Name, System};

#[test]
fn machine_names_are_plain() {
    for good in ["work", "a", "personal-2", "x".repeat(32).as_str()] {
        Name::check_machine(good).unwrap();
    }
    for bad in [
        "",
        "Work",
        "2work",
        "-work",
        "work_1",
        "wörk",
        &"x".repeat(33),
    ] {
        assert!(Name::check_machine(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_image_is_named_after_its_file() {
    let name = Name::of_image(Path::new("/x/Win11_24H2 English.iso"));
    assert_eq!(name, "win11_24h2-english");
    Name::check_template(&name).unwrap();
    assert!(Name::check_template(".hidden").is_err());
    assert!(Name::check_template("").is_err());
}

#[test]
fn labels_and_systems_round_trip() {
    for label in Label::ALL {
        assert_eq!(label.name().parse::<Label>(), Ok(label));
    }
    assert!("pink".parse::<Label>().is_err());
    for system in [System::Linux, System::Windows] {
        assert_eq!(system.name().parse::<System>(), Ok(system));
    }
    assert!("macos".parse::<System>().is_err());
}
