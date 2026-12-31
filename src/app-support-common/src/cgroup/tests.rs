use super::*;

#[test]
fn the_kernels_numbers_are_found_by_their_whole_name() {
    let stat = "anon 4096\nfile 9\nshmem 8192\nanon_thp 7\n";
    assert_eq!(Cgroup::count(stat, "anon"), Some(4096));
    assert_eq!(Cgroup::count(stat, "shmem"), Some(8192));
    let io = "wchar: 5\nwrite_bytes: 12\ncancelled_write_bytes: 3\n";
    assert_eq!(Cgroup::count(io, "write_bytes:"), Some(12));
    assert_eq!(Cgroup::count(io, "read_bytes:"), None);
}

#[test]
fn a_group_is_named_from_the_root_of_all() {
    let group = Cgroup::named("/user.slice/a.scope\n").unwrap();
    assert_eq!(group.path(), Path::new("/sys/fs/cgroup/user.slice/a.scope"));
    // What systemd says of a unit that does not run, and Podman of a
    // container that does not.
    assert_eq!(Cgroup::named(""), None);
    assert_eq!(Cgroup::named("/"), None);
}

#[test]
fn nothing_is_made_where_a_group_has_been() {
    let gone = Cgroup::at(&std::env::temp_dir().join("losos-no-such-group"));
    assert!(gone.freeze().is_err());
    assert!(!gone.is_there());
    assert!(!gone.is_frozen());
}

#[test]
fn only_the_guest_in_a_unit_is_frozen() {
    let unit = std::env::temp_dir().join(format!("losos-unit-{}", std::process::id()));
    fs::create_dir_all(unit.join("guest")).unwrap();
    for file in ["cgroup.freeze", "guest/cgroup.freeze"] {
        fs::write(unit.join(file), "0").unwrap();
    }
    let group = Cgroup::at(&unit);
    group.freeze().unwrap();
    assert!(group.is_frozen());
    assert_eq!(fs::read_to_string(unit.join("cgroup.freeze")).unwrap(), "0");
    group.thaw().unwrap();
    assert!(!group.is_frozen());
    fs::remove_dir_all(unit).unwrap();
}
