use super::*;

/// A computer of two cards, the second of which has the screen.
struct Computer(tempfile::TempDir);

impl Computer {
    fn new() -> Self {
        let computer = Self(tempfile::tempdir().unwrap());
        for (node, driver, screen) in [
            ("renderD128", "nouveau", "0"),
            ("renderD129", "amdgpu", "1"),
        ] {
            let device = computer.path("cards").join(node).join("device");
            std::fs::create_dir_all(&device).unwrap();
            symlink(format!("../../drivers/{driver}"), device.join("driver")).unwrap();
            symlink("../../../bus/pci", device.join("subsystem")).unwrap();
            std::fs::write(device.join("boot_vga"), screen).unwrap();
            std::fs::write(device.join("vendor"), "0x1002\n").unwrap();
            let minor = node.trim_start_matches("renderD");
            std::fs::write(device.with_file_name("dev"), format!("226:{minor}\n")).unwrap();
        }
        std::fs::create_dir(computer.path("drivers")).unwrap();
        for file in ["radeon_icd.x86_64.json", "nouveau_icd.x86_64.json"] {
            std::fs::write(computer.path("drivers").join(file), "{}").unwrap();
        }
        computer
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn card(&self, chosen: Option<&str>) -> Option<Card> {
        let places = Places {
            cards: &self.path("cards"),
            drivers: &self.path("drivers"),
        };
        Card::among(places, chosen.map(Into::into).as_ref())
    }
}

#[test]
fn the_card_with_the_screen_comes_first() {
    let computer = Computer::new();
    let card = computer.card(None).unwrap();
    assert_eq!(card.node(), Path::new("/dev/dri/renderD129"));
    assert!(
        card.drivers
            .to_string_lossy()
            .ends_with("radeon_icd.x86_64.json")
    );
}

#[test]
fn without_the_first_the_other_is_taken() {
    let computer = Computer::new();
    std::fs::remove_dir_all(computer.path("cards/renderD129")).unwrap();
    let card = computer.card(None).unwrap();
    assert_eq!(card.node(), Path::new("/dev/dri/renderD128"));
}

#[test]
fn a_card_nothing_draws_on_is_none() {
    let computer = Computer::new();
    std::fs::remove_dir_all(computer.path("drivers")).unwrap();
    assert_eq!(computer.card(None), None);
    let chosen = computer.card(Some("/own.json")).unwrap();
    assert_eq!(chosen.drivers, "/own.json");
}

#[test]
fn a_driver_finds_what_it_reads() {
    let computer = Computer::new();
    let folder = computer.path("sys");
    computer.card(None).unwrap().describe(&folder).unwrap();
    let device = folder.join("dev/char/226:129/device");
    let vendor = std::fs::read_to_string(device.join("vendor")).unwrap();
    assert_eq!(vendor, "0x1002\n");
    assert!(device.join("drm/renderD129").is_dir());
    assert!(folder.join("fs/cgroup").is_dir());
    assert!(
        device
            .join("subsystem")
            .read_link()
            .unwrap()
            .ends_with("pci")
    );
}
