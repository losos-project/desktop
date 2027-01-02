use std::sync::mpsc::channel;

use super::Confine;

#[test]
fn of_nvidias_devices_only_the_cards_are_open() {
    let folder = std::env::temp_dir().join(format!("losos-nvidia-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    for name in [
        "nvidia0",
        "nvidiactl",
        "nvidia-modeset",
        "nvidia-uvm",
        "sda",
    ] {
        std::fs::write(folder.join(name), "").unwrap();
    }
    let mut open = Confine::nvidia(&folder);
    open.sort();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(open, ["nvidia0", "nvidiactl"].map(|name| folder.join(name)));
}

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
            let confine = Confine {
                settings: None,
                ..Confine::new(None)
            };
            confine.enforce().unwrap();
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

#[test]
fn a_first_choice_is_seen() {
    let home = std::env::temp_dir().join(format!("losos-choice-{}", std::process::id()));
    let settings = home.join("derisk");
    let file = settings.join("settings.conf");
    let (confined, is_confined) = channel();
    let (chosen, is_chosen) = channel();
    let read = std::thread::spawn({
        let file = file.clone();
        move || {
            let confine = Confine {
                settings: Some(settings),
                ..Confine::new(None)
            };
            confine.enforce().unwrap();
            confined.send(()).unwrap();
            is_chosen.recv().unwrap();
            std::fs::read_to_string(file)
        }
    });
    is_confined.recv().unwrap();
    // As derisk does, which makes its folder with the first setting.
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "graphics.off = org.derisk.windows").unwrap();
    chosen.send(()).unwrap();
    let read = read.join().unwrap();
    std::fs::remove_dir_all(&home).unwrap();
    assert_eq!(read.unwrap(), "graphics.off = org.derisk.windows");
}
