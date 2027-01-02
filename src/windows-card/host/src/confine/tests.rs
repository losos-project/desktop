use super::Confine;

#[test]
fn a_home_is_closed() {
    let folder = std::env::temp_dir().join(format!("losos-confine-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("file");
    std::fs::write(&file, "a person's").unwrap();
    // Only this thread is confined, as the test's others go on.
    let read = std::thread::spawn({
        let file = file.clone();
        move || {
            Confine::new(None).enforce().unwrap();
            (
                std::fs::read(&file).is_ok(),
                std::fs::read("/proc/self/stat").is_ok(),
            )
        }
    });
    let (home, kernel) = read.join().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(kernel);
    // A kernel without Landlock forbids nothing, as some builders have.
    let landlock = std::fs::read_to_string("/sys/kernel/security/lsm")
        .is_ok_and(|modules| modules.contains("landlock"));
    assert!(!(home && landlock));
}
