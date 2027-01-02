use std::os::unix::fs::symlink;

use super::*;

#[test]
fn only_a_card_with_3d_draws() {
    for (driver, features, draws) in [
        ("amdgpu", None, true),
        ("nvidia", None, true),
        ("virtio_gpu", Some("1100"), true),
        ("virtio_gpu", Some("0100"), false),
        ("vgem", None, false),
        ("faux_driver", None, false),
    ] {
        let cards = tempfile::tempdir().unwrap();
        assert!(!Drawing::among(cards.path()));
        let screen = cards.path().join("card0/device");
        std::fs::create_dir_all(&screen).unwrap();
        symlink("../drivers/amdgpu", screen.join("driver")).unwrap();
        assert!(!Drawing::among(cards.path()));
        let device = cards.path().join("renderD128/device");
        std::fs::create_dir_all(&device).unwrap();
        symlink(format!("../drivers/{driver}"), device.join("driver")).unwrap();
        if let Some(features) = features {
            std::fs::write(device.join("features"), features).unwrap();
        }
        assert_eq!(Drawing::among(cards.path()), draws, "{driver}");
    }
}

#[test]
fn a_plain_display_in_a_slot_does_not_draw() {
    for (features, draws) in [("1100", true), ("0100", false)] {
        let cards = tempfile::tempdir().unwrap();
        let slot = cards.path().join("renderD128/device");
        std::fs::create_dir_all(slot.join("virtio1")).unwrap();
        symlink("../drivers/virtio-pci", slot.join("driver")).unwrap();
        assert!(!Drawing::among(cards.path()));
        std::fs::write(slot.join("virtio1/features"), features).unwrap();
        assert_eq!(Drawing::among(cards.path()), draws, "{features}");
    }
}
