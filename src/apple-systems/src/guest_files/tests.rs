use super::*;

#[test]
fn the_language_stays_the_persons() {
    assert_eq!(GuestFiles::language("sk_SK.UTF-8"), "sk");
    assert_eq!(GuestFiles::language("C.UTF-8"), "en");
    assert_eq!(GuestFiles::language(""), "en");
}

#[test]
fn copies_programs_to_run() {
    let folder = std::env::temp_dir().join(format!("apple-systems-files-{}", std::process::id()));
    let (from, to) = (folder.join("from"), folder.join("to"));
    fs::create_dir_all(from.join("Some.plugin")).unwrap();
    fs::write(from.join("Some.plugin/Some"), [0xCF, 0xFA, 0xED, 0xFE, 1]).unwrap();
    fs::write(from.join("Some.plugin/Info.plist"), "text").unwrap();
    for _ in 0..2 {
        GuestFiles::copy(&from, &to).unwrap();
    }
    let mode = |name: &str| to.join(name).metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!(mode("Some.plugin/Some"), 0o755);
    assert_eq!(mode("Some.plugin/Info.plist"), 0o644);
    fs::remove_dir_all(folder).unwrap();
}
