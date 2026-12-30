use super::*;
use crate::usb::Device;

#[test]
fn parents_and_ports() {
    assert_eq!(parent_port("1-2"), Some(("usb1".into(), 2)));
    assert_eq!(parent_port("3-1.4.2"), Some(("3-1.4".into(), 2)));
    assert_eq!(parent_port("usb1"), None);
}

#[test]
fn a_device_is_configured_as_it_was_judged() {
    let dir = std::env::temp_dir().join(format!("losos-configure-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let value = dir.join("bConfigurationValue");
    let device = |devnum, configuration| Device {
        devnum,
        configuration,
        ..Device::default()
    };
    fs::write(dir.join("devnum"), "7\n").unwrap();
    for (active, judged, then) in [
        ("", 1, "1"),
        ("", 0, "0"),
        ("2\n", 1, "1"),
        ("1\n", 1, "1\n"),
    ] {
        fs::write(&value, active).unwrap();
        configure(&dir, &device(7, judged)).unwrap();
        assert_eq!(fs::read_to_string(&value).unwrap(), then);
    }
    // Another device, at the same port since.
    fs::write(&value, "").unwrap();
    assert!(configure(&dir, &device(6, 1)).is_err());
    assert_eq!(fs::read_to_string(&value).unwrap(), "");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_the_device_that_was_judged_is_allowed() {
    let dir = std::env::temp_dir().join(format!("losos-allow-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let allowed = dir.join("authorized");
    let device = |devnum| Device {
        devnum,
        ..Device::default()
    };
    fs::write(dir.join("devnum"), "7\n").unwrap();
    fs::write(&allowed, "0\n").unwrap();
    // Another device, at the same port since.
    assert!(device(6).allow(&dir).is_err());
    assert_eq!(fs::read_to_string(&allowed).unwrap(), "0\n");
    device(7).allow(&dir).unwrap();
    assert_eq!(fs::read_to_string(&allowed).unwrap(), "1");
    fs::remove_dir_all(&dir).unwrap();
}
