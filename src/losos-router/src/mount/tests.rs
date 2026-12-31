use super::*;

#[test]
fn paths_are_the_system_s_own() {
    let places = Places::within(Path::new("/t"));
    let windows = Mount::of(System::Windows, &places);
    let file = windows.path_here("/C:/Users/Me").join("a b.docx");
    assert_eq!(
        windows.path_there(&file).as_deref(),
        Some(r"C:\Users\Me\a b.docx")
    );
    let ubuntu = Mount::of(System::Ubuntu, &places);
    let file = ubuntu.path_here("/home/losos").join("a.md");
    assert_eq!(
        ubuntu.path_there(&file).as_deref(),
        Some("/home/losos/a.md")
    );
    assert_eq!(ubuntu.path_there(Path::new("/etc/passwd")), None);
}

#[test]
fn a_mount_is_told_from_the_kernel_s_list() {
    let mounts = "losos-macos /run/user/1/losos-router/files/macOS\\04027 fuse.sshfs rw 0 0\n";
    let folder = Path::new("/run/user/1/losos-router/files/macOS 27");
    assert!(Mount::is_in(mounts, folder));
    assert!(!Mount::is_in(
        mounts,
        Path::new("/run/user/1/losos-router/files/macOS")
    ));
}
