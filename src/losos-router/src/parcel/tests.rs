use super::*;

#[test]
fn a_disc_goes_whole_and_without_its_links() {
    let folder = std::env::temp_dir().join(format!("losos-router-parcel-{}", std::process::id()));
    let (from, to) = (folder.join("OFFICE"), folder.join("to"));
    fs::create_dir_all(from.join("office/data")).unwrap();
    fs::write(from.join("setup.exe"), "setup").unwrap();
    fs::write(from.join("office/data/1:2.cab"), "data").unwrap();
    std::os::unix::fs::symlink("/etc/passwd", from.join("link")).unwrap();
    Parcel::copy(&from, &to).unwrap();
    assert_eq!(fs::read_to_string(to.join("setup.exe")).unwrap(), "setup");
    let data = fs::read_to_string(to.join("office/data/1_2.cab"));
    assert_eq!(data.unwrap(), "data");
    assert!(!to.join("link").exists());
    fs::remove_dir_all(&folder).unwrap();
}
