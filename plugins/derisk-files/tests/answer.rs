//! The whole check, on a computer that is a list of files.

mod computer;

use computer::Computer;
use derisk_files::Refusal;
use losos_plugin::fs::Kind;

#[test]
fn a_good_flatpak_is_the_answer() {
    let files = format!("{}/files", Computer::deployment());
    assert_eq!(Computer::good().answer(), Ok(files.clone()));
    let newer = Computer::good().with(&format!("{files}/share/derisk/built"), "101");
    assert_eq!(newer.answer(), Ok(files));
}

#[test]
fn without_a_flatpak_there_is_no_answer() {
    let installed = Computer::installed();
    let deployed = format!("{}/deploy", Computer::deployment());
    for path in ["/flatpak/repo/config", "/key", &installed, &deployed] {
        let refused = Computer::good().without(path).answer();
        assert_eq!(refused, Err(Refusal::Missing(path.to_owned())));
    }
}

#[test]
fn the_remote_must_have_the_images_key_and_be_checked() {
    let keyring = "/flatpak/repo/losos.trustedkeys.gpg";
    for other in [
        vec![0x98, 2, 1, 3],
        [Computer::key(), [0x98, 2, 1, 3]].concat(),
        Vec::new(),
    ] {
        let computer = Computer::good().with(keyring, other);
        assert_eq!(computer.answer(), Err(Refusal::OtherKey));
    }
    // Two files without a key are not the same key.
    let none = Computer::good().with(keyring, "").with("/key", "");
    assert_eq!(none.answer(), Err(Refusal::OtherKey));
    let unchecked = "[remote \"losos\"]\ngpg-verify=false\n";
    let computer = Computer::good().with("/flatpak/repo/config", unchecked);
    assert_eq!(
        computer.answer(),
        Err(Refusal::Unsigned("losos".to_owned()))
    );
}

#[test]
fn it_must_come_from_that_remote() {
    let deploy = format!("{}/deploy", Computer::deployment());
    let commit = Computer::commit();
    for origin in [
        format!("other\0{commit}\0"),
        format!("losos\0{}\0", "0".repeat(64)),
    ] {
        let computer = Computer::good().with(&deploy, origin);
        assert_eq!(
            computer.answer(),
            Err(Refusal::OtherRemote("losos".to_owned()))
        );
    }
    let installed = Computer::installed();
    for name in [
        "",
        "../../../../../../tmp",
        &"A".repeat(64),
        &"0".repeat(63),
    ] {
        let computer = Computer::good().with(&installed, name);
        assert_eq!(computer.answer(), Err(Refusal::NoCommit(installed.clone())));
    }
}

#[test]
fn only_root_may_change_it() {
    let files = format!("{}/files", Computer::deployment());
    for path in [
        "/flatpak",
        "/flatpak/app",
        "/flatpak/repo",
        &Computer::deployment(),
        &files,
    ] {
        for (uid, mode) in [(1000, 0o755), (0, 0o775), (0, 0o757)] {
            let computer = Computer::good().odd(path, Kind::Dir, uid, mode);
            assert_eq!(computer.answer(), Err(Refusal::Changeable(path.to_owned())));
        }
        let link = Computer::good().odd(path, Kind::Symlink, 0, 0o777);
        assert_eq!(link.answer(), Err(Refusal::NotADirectory(path.to_owned())));
    }
}

#[test]
fn an_older_one_is_left_alone() {
    let built = format!("{}/files/share/derisk/built", Computer::deployment());
    for time in ["99", "", "soon", "-5"] {
        let computer = Computer::good().with(&built, time);
        assert_eq!(computer.answer(), Err(Refusal::Older));
    }
}
