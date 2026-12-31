use super::*;

#[test]
fn a_system_is_busy_only_shortly_after_a_change() {
    let root = std::env::temp_dir().join(format!("losos-router-lock-{}", std::process::id()));
    let places = Places::within(&root);
    let is_busy = |system| Lock::is_busy(system, &places);
    assert!(!is_busy(System::Macos));
    let lock = Lock::take(System::Macos, "1", &places).unwrap().unwrap();
    assert!(Lock::take(System::Macos, "1", &places).unwrap().is_none());
    lock.touch();
    assert!(is_busy(System::Macos));
    // Another system whose name starts the same is another one.
    assert!(!is_busy(System::MacosArm64) && !is_busy(System::Windows));
    let earlier = SystemTime::now() - Duration::from_mins(1);
    lock.0.set_modified(earlier).unwrap();
    assert!(!is_busy(System::Macos));
    lock.stay();
    assert!(is_busy(System::Macos));
    drop(lock);
    assert!(!is_busy(System::Macos));
    fs::remove_dir_all(&root).unwrap();
}
