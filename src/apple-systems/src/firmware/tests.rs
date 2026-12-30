use super::*;

#[test]
fn every_system_downloads_from_apple_and_fits_its_room() {
    for system in [System::Ios, System::Ipados, System::Watchos] {
        let firmware = Firmware::of(system);
        assert!(firmware.url.starts_with("https://updates.cdn-apple.com/"));
        assert!(firmware.bytes() < system.gigabytes() * 1_000_000_000);
    }
    let tree = Firmware::of(System::Ios).members[0];
    assert_eq!(tree.file_name(), "DeviceTree.d27ap.im4p");
}
