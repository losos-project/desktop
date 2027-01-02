//! Files that a guest and its setup leave.

use std::time::SystemTime;

use super::*;

impl Places {
    /// macOS's folders, all under `folder`.
    pub fn under(folder: &Path) -> Self {
        Self {
            state: folder.join("state"),
            runtime: folder.join("runtime"),
            ..Self::of(Guest::Macos)
        }
    }
}

#[test]
fn finds_the_disk_where_dockur_puts_it() {
    let data = std::env::temp_dir().join(format!("losos-app-support-{}", std::process::id()));
    let places = Places {
        data: data.clone(),
        ..Places::of(Guest::Macos)
    };
    let version = places.data().join("15");
    fs::create_dir_all(&version).unwrap();
    fs::write(version.join("base.dmg"), [1; 5000]).unwrap();
    // Made, but nothing is in it yet.
    let disk = fs::File::create(version.join("data.img")).unwrap();
    disk.set_len(1 << 30).unwrap();
    assert_eq!(places.disk(), 0);

    fs::write(version.join("data.img"), [1; 5000]).unwrap();
    disk.sync_all().unwrap();
    assert!((5000..100_000).contains(&places.disk()));
    fs::remove_dir_all(data).unwrap();
}

#[test]
fn remembers_since_when_the_stop_sign_is_shown() {
    let state = std::env::temp_dir().join(format!("losos-stop-sign-{}", std::process::id()));
    fs::create_dir_all(&state).unwrap();
    let places = Places {
        state: state.clone(),
        ..Places::of(Guest::Macos)
    };
    assert_eq!(places.sign_age(), Duration::ZERO);
    let hour = SystemTime::now() - Duration::from_hours(1);
    let note = fs::File::options()
        .write(true)
        .open(state.join("stop-sign"));
    note.unwrap().set_modified(hour).unwrap();
    assert!(places.sign_age() >= Duration::from_hours(1));

    places.sign_gone();
    assert_eq!(places.sign_age(), Duration::ZERO);
    fs::remove_dir_all(state).unwrap();
}
