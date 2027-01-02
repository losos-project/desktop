use super::*;

/// A directory of its own for each test.
fn directory(name: &str) -> PathBuf {
    let process = std::process::id();
    let directory = std::env::temp_dir().join(format!("losos-focus-{name}-{process}"));
    let _ = fs::remove_dir_all(&directory);
    directory
}

#[test]
fn focus_lasts_until_the_last_holder_lets_go() {
    let directory = directory("last");
    let holders = Holders::open(&directory).unwrap();
    assert_eq!(holders.now(), []);
    holders.add(Holder::Fullscreen).unwrap();
    holders.add(Holder::GameMode).unwrap();
    holders.add(Holder::GameMode).unwrap();
    assert_eq!(holders.now(), [Holder::GameMode, Holder::Fullscreen]);
    holders.remove(Holder::GameMode).unwrap();
    assert_eq!(holders.now(), [Holder::Fullscreen]);
    holders.remove(Holder::Fullscreen).unwrap();
    // One that never held it lets go without a fault.
    holders.remove(Holder::Hand).unwrap();
    assert_eq!(holders.now(), []);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_second_waits_for_the_first() {
    let directory = directory("turns");
    let first = Holders::open(&directory).unwrap();
    let turn = File::open(directory.join("turn")).unwrap();
    assert!(turn.try_lock().is_err());
    drop(first);
    assert!(turn.try_lock().is_ok());
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn a_holder_is_found_by_its_name_only() {
    for holder in Holder::all() {
        assert_eq!(Holder::named(holder.key()), Some(holder));
    }
    assert_eq!(Holder::named("../hand"), None);
}
