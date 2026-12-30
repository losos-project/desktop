use super::Kept;
use crate::{Error, Order, arguments::Access, definition::Definition};

fn words(xml: &str) -> String {
    Kept::words(&Kept::arguments(xml))
}

#[test]
fn a_kept_windows_machine_keeps_its_devices_in_their_places() {
    let words = words(Kept::windows());
    for expected in [
        "guest=win",
        "b49d2155-b0eb-40dd-94b2-a344c625feb3",
        "pc-q35-11.1,memory-backend=memory,vmport=off,dump-guest-core=off,hpet=off,smm=off,pflash0=firmware",
        ",hv-time=on,hv-relaxed=on,hv-vapic=on,hv-spinlocks=8191,",
        "base=localtime,driftfix=slew",
        r#""addr":"00.0","bootindex":1,"bus":"pci.4","drive":"disk0","driver":"virtio-blk-pci""#,
        r#""bootindex":2,"bus":"ide.0","drive":"disk1","driver":"ide-cd""#,
        r#""bus":"ide.1","drive":"disk2","driver":"ide-cd""#,
        r#""addr":"02.0","bus":"pcie.0","chassis":1,"driver":"pcie-root-port","id":"pci.1","multifunction":true,"port":16"#,
        r#""mac":"52:54:00:fb:b7:35""#,
        r#""tpmdev":"tpm0""#,
        "unix=on,addr=/run/losos-machine-screens/test/screen.sock,disable-ticketing=on",
        "spicevmc,id=viewer,name=vdagent",
    ] {
        assert!(words.contains(expected), "{expected} in\n{words}");
    }
    assert!(!words.contains("vsock"), "{words}");
}

#[test]
fn the_gaming_machine_does_not_say_it_is_one() {
    let words = words(Kept::gaming());
    for expected in [
        ",kvm=off",
        ",hv-vendor-id=LososGaming",
        "topoext=on",
        ",host-cache-info=on",
        "12,sockets=1,cores=6,threads=2",
        "driver=cfi.pflash01,property=secure,value=on",
        ",smm=on",
        r#""driver":"e1000e""#,
        r#""host":"0000:01:00.1""#,
        r#""mem-path":"/dev/shm/looking-glass""#,
        "image-compression=off",
    ] {
        assert!(words.contains(expected), "{expected} in\n{words}");
    }
    for unwanted in ["virtio-blk", "virtio-net", "virtio-balloon", "vhost"] {
        assert!(!words.contains(unwanted), "{unwanted} in\n{words}");
    }
}

#[test]
fn a_monitor_of_its_own_brings_a_keyboard() {
    let arguments = Kept::arguments(Kept::monitor());
    let words = Kept::words(&arguments);
    assert!(
        words.contains(r#""grab_all":true,"id":"input0""#),
        "{words}"
    );
    assert!(words.contains("intel-iommu") && words.contains("kernel-irqchip=split"));
    assert!(arguments.files().iter().any(|file| {
        file.path() == "/dev/input/by-id/usb-kbd-event-kbd" && file.access() == Access::Write
    }));
}

#[test]
fn qemu_opens_no_disk_itself() {
    let arguments = Kept::arguments(Kept::windows());
    let words = Kept::words(&arguments);
    assert!(!words.contains("/var/lib/libvirt"), "{words}");
    let disks: Vec<(&str, Access)> = arguments
        .files()
        .iter()
        .filter(|file| file.path().starts_with("/var/lib/libvirt/images"))
        .map(|file| (file.path(), file.access()))
        .collect();
    assert_eq!(
        disks[0],
        (
            "/var/lib/libvirt/images/pm-machine-win.qcow2",
            Access::Write
        )
    );
    assert_eq!(disks[1].1, Access::Read);
    assert_eq!(disks.len(), 3);
}

#[test]
fn what_is_not_built_is_named() {
    let odd = Kept::bios().replace("</devices>", "<smartcard mode='host'/></devices>");
    let error = Definition::read(&odd).unwrap_err();
    assert!(matches!(&error, Error::Unsupported(what) if what.contains("smartcard")));
    let odd = Kept::bios().replace("pool='default'", "pool='other'");
    assert!(matches!(Definition::read(&odd), Err(Error::Unsupported(_))));
    let odd = Kept::bios().replace("volume='pm", "volume='../pm");
    assert!(matches!(Definition::read(&odd), Err(Error::Name(_))));
    let odd = Kept::bios().replace("<title>", "<title>\u{e000}");
    assert!(Definition::read(&odd).is_err());
}

#[test]
fn files_go_by_the_numbers_they_come_under() {
    let words = vec!["fd=\u{e000}file1\u{e000},set=2".to_owned(), "-S".to_owned()];
    let order = Order::new("/qemu".to_owned(), words);
    assert_eq!(Order::read(&order.text()).unwrap(), order);
    assert_eq!(order.numbered("file0:file1").unwrap(), ["fd=4,set=2", "-S"]);
    assert!(order.numbered("file0").is_err());
}

#[test]
fn every_kept_machine_gets_its_files_by_number() {
    for xml in Kept::all() {
        let arguments = Kept::arguments(xml);
        let names: Vec<_> = arguments
            .files()
            .iter()
            .map(crate::arguments::Handed::name)
            .collect();
        let order = Order::new("qemu".to_owned(), arguments.words().to_vec());
        let order = Order::read(&order.text()).unwrap();
        let words = order.numbered(&names.join(":")).unwrap().join("\n");
        assert!(!words.contains("file0") && !words.contains('\u{e000}'));
        assert!(order.numbered("another").is_err() || names.is_empty());
    }
}
