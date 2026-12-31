use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::*;
use crate::config::Shared;

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn settings_are_copied_once_and_as_closed_as_they_were() {
    let folder = tempfile::tempdir().unwrap();
    let theirs = folder.path();
    fs::create_dir_all(theirs.join(".ssh")).unwrap();
    fs::create_dir_all(theirs.join(".config/git")).unwrap();
    fs::write(theirs.join(".ssh/id"), "key").unwrap();
    fs::write(theirs.join(".config/git/config"), "one").unwrap();
    fs::write(theirs.join(".config/other"), "").unwrap();
    for (path, mode) in [(".ssh", 0o700), (".ssh/id", 0o600)] {
        fs::set_permissions(theirs.join(path), PermissionsExt::from_mode(mode)).unwrap();
    }
    std::os::unix::fs::symlink("Dotfiles/bashrc", theirs.join(".bashrc")).unwrap();

    let home = Home::new(theirs, Shared::Folders);
    home.prepare().unwrap();
    let names = [".ssh", ".config/git", ".bashrc", ".missing"].map(PathBuf::from);
    let settings = Settings {
        home: &home,
        names: &names,
    };
    settings.bring();
    let own = home.own();
    assert_eq!(fs::read_to_string(own.join(".ssh/id")).unwrap(), "key");
    assert_eq!(mode(&own.join(".ssh")), 0o700);
    assert_eq!(mode(&own.join(".ssh/id")), 0o600);
    let link = fs::read_link(own.join(".bashrc")).unwrap();
    assert_eq!(link, Path::new("Dotfiles/bashrc"));
    assert!(!own.join(".config/other").exists());

    fs::write(theirs.join(".config/git/config"), "two").unwrap();
    fs::remove_file(own.join(".ssh/id")).unwrap();
    settings.bring();
    let config = fs::read_to_string(own.join(".config/git/config")).unwrap();
    assert_eq!(config, "one");
    assert!(!own.join(".ssh/id").exists());
}
