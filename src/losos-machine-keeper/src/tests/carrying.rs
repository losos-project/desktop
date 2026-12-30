//! Taking over what libvirt kept.

use std::{fs, process::Command};

use super::{Kept, keeping::Desk};
use crate::{
    Libvirt, Name, Note,
    definition::{Definition, Image, Place},
    qcow2::Qcow2,
};

impl Desk {
    fn libvirt(&self) -> Libvirt {
        let definitions = self.folder.path().join("qemu");
        fs::create_dir_all(definitions.join("autostart")).unwrap();
        Libvirt::at(definitions, self.folder.path().join("guests"))
    }

    /// A qcow2 header that names `under`, in the format `raw`.
    fn image(&self, name: &str, under: Option<&str>) {
        let folder = self.folder.path().join("images");
        fs::create_dir_all(&folder).unwrap();
        let mut image = vec![0; 4096];
        image[..4].copy_from_slice(b"QFI\xfb");
        image[7] = 3;
        image[103] = 104;
        if let Some(under) = under {
            image[104..108].copy_from_slice(&0xe279_2aca_u32.to_be_bytes());
            image[111] = 3;
            image[112..115].copy_from_slice(b"raw");
            image[14..16].copy_from_slice(&512_u16.to_be_bytes());
            image[19] = u8::try_from(under.len()).unwrap();
            image[512..512 + under.len()].copy_from_slice(under.as_bytes());
        }
        fs::write(folder.join(name), image).unwrap();
    }

    /// The first disk of the machine in `xml`.
    fn volume(xml: &str) -> String {
        let machine = Definition::read(xml).unwrap();
        machine.volumes().next().unwrap().to_owned()
    }
}

#[test]
fn a_machine_comes_with_what_is_under_its_disk() {
    let desk = Desk::new();
    let libvirt = desk.libvirt();
    let xml = Kept::windows();
    let own = Desk::volume(xml);
    desk.image(&own, Some("/var/lib/libvirt/images/pm-template-a"));
    fs::write(desk.folder.path().join("images/pm-template-a"), "raw").unwrap();
    fs::write(libvirt.definitions().join("win.xml"), xml).unwrap();
    fs::write(libvirt.definitions().join("autostart/win.xml"), "").unwrap();
    let machine = Definition::read(xml).unwrap();
    let ran = format!("default {}\n", machine.uuid().unwrap());
    fs::write(libvirt.guests(), ran).unwrap();
    desk.keeper.carry(&libvirt, &["other"]).unwrap();

    let name = Name::new("win").unwrap();
    let store = &desk.keeper.store();
    for note in [Note::Carried, Note::Autostart, Note::Resume] {
        assert!(store.has(&name, note), "{note:?}");
    }
    assert!(!libvirt.definitions().join("autostart/win.xml").exists());
    assert_eq!(fs::read_to_string(libvirt.guests()).unwrap(), "default \n");
    let kept = Definition::read(&store.read(&name).unwrap()).unwrap();
    let backing = &kept.devices().disks()[0].backing();
    assert_eq!(backing.len(), 1);
    assert_eq!(
        backing[0].place(),
        &Place::Volume("pm-template-a".to_owned())
    );
    assert_eq!(backing[0].image(), Image::Raw);
    // Once is enough, and a machine that was left out stays out.
    fs::write(libvirt.definitions().join("win.xml"), "<broken").unwrap();
    fs::write(libvirt.definitions().join("bios.xml"), Kept::bios()).unwrap();
    desk.keeper.carry(&libvirt, &["bios"]).unwrap();
    assert_eq!(store.names().unwrap(), [name]);
}

#[test]
fn a_disk_that_names_a_file_of_the_computers_does_not_get_it() {
    for under in [
        "/etc/shadow",
        "/var/lib/libvirt/images/../../../../etc/shadow",
    ] {
        let desk = Desk::new();
        let libvirt = desk.libvirt();
        desk.image(&Desk::volume(Kept::windows()), Some(under));
        fs::write(libvirt.definitions().join("win.xml"), Kept::windows()).unwrap();
        desk.keeper.carry(&libvirt, &[]).unwrap();
        let xml = desk.keeper.store().read(&Name::new("win").unwrap());
        assert_eq!(xml.unwrap(), Kept::windows());
    }
}

#[test]
fn an_image_of_qemus_reads_as_it_says() {
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join("layer");
    let made = Command::new("qemu-img")
        .args([
            "create", "-q", "-u", "-f", "qcow2", "-F", "qcow2", "-b", "/a/b",
        ])
        .args([image.as_os_str(), "1G".as_ref()])
        .status();
    // Not every builder has it.
    if made.is_ok_and(|made| made.success()) {
        let under = Qcow2::read(&image).unwrap().under();
        assert_eq!(under, Some(("/a/b".to_owned(), Some(Image::Qcow2))));
        assert_eq!(Qcow2::format(&image).unwrap(), Image::Qcow2);
    }
}
