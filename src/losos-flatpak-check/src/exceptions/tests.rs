use super::*;

#[test]
fn losos_leaves_the_allocator_out_of_art() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../nixos/flatpak-exceptions"
    );
    let exceptions = Exceptions::new(Path::new(folder)).unwrap();
    let art = "app/us.pixls.art.ART/x86_64/stable";
    assert!(exceptions.leave_out("flathub", art));
    assert!(!exceptions.leave_out("flatpark", art));
    assert!(!exceptions.leave_out("flathub", "app/org.example.App/x86_64/stable"));
}
