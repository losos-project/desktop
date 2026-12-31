use super::*;

#[test]
fn the_guest_is_in_use_only_while_a_window_is_open() {
    let path = std::env::temp_dir().join(format!("app-windows-used-{}", std::process::id()));
    let mut used = Used {
        file: File::create(&path).ok(),
        held: false,
    };
    let sleeper = File::open(&path).unwrap();
    let is_free = || {
        let free = sleeper.try_lock().is_ok();
        sleeper.unlock().unwrap();
        free
    };
    assert!(is_free());
    used.while_open(true);
    used.while_open(true);
    assert!(!is_free());
    used.while_open(false);
    assert!(is_free());
    fs::remove_file(path).unwrap();
}
