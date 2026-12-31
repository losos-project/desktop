use std::fs;

use super::*;

#[test]
fn a_folder_that_is_there_is_listed_with_its_path() {
    let root = std::env::temp_dir().join(format!("losos-router-folders-{}", std::process::id()));
    let places = Places::within(&root);
    let data = root.join("home/.var/app");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(root.join("home/.local/share/ios-app-support/root/private/var")).unwrap();
    let lines: Vec<_> = Folder::all(&places).iter().map(Folder::line).collect();
    let ios = root.join("home/.local/share/ios-app-support/root");
    assert_eq!(
        lines,
        [
            format!("ios\tiOS\t{}", ios.display()),
            format!("flatpak\tApp Data\t{}", data.display())
        ]
    );
    assert_eq!(Folder::open("flatpak", &places), Ok(data));
    assert!(Folder::open("dos", &places).is_err());
    fs::remove_dir_all(&root).unwrap();
}
