use super::*;

#[test]
fn only_a_mac_is_told_its_display() {
    let told: Vec<String> = System::all()
        .into_iter()
        .filter_map(MacFiles::panel)
        .collect();
    assert_eq!(told, ["1920x1080@160"]);
}

#[test]
fn the_macs_time_zone_is_the_systems() {
    let root = std::env::temp_dir().join(format!("mac-files-{}", std::process::id()));
    let link = root.join("private/etc/localtime");
    let mac = MacFiles::new(&root);
    mac.time_zone().unwrap();
    mac.time_zone().unwrap();
    let zone = fs::read_link(&link).unwrap();
    assert_eq!(zone, Path::new("/var/db/timezone/localtime"));
    fs::remove_dir_all(root).unwrap();
}
