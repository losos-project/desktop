//! What the machine's definition holds, and that it is read back.

use losos_gaming::domain::{recorded, xml, Input, Os, Recorded, Screen, Spec};
use losos_machine_keeper::Keeper;

fn spec(screen: Screen, installing: bool) -> Spec {
    Spec {
        os: Os::Windows,
        memory_mib: 16384,
        cores: 6,
        threads: 2,
        amd: true,
        functions: vec!["0000:01:00.0".into(), "0000:01:00.1".into()],
        pads: vec![(0x045e, 0x0b12)],
        inputs: vec![Input {
            path: "/dev/input/by-id/usb-kbd-event-kbd".into(),
            keyboard: true,
        }],
        screen,
        installing,
        media: vec!["losos-gaming-windows.iso".into()],
    }
}

#[test]
fn the_machine_does_not_say_it_is_one() {
    let xml = xml(&spec(Screen::LookingGlass, false));
    for wanted in [
        "<hidden state='on'/>",
        "<vendor_id state='on' value='LososGaming'/>",
        "<smbios mode='host'/>",
        "mode='host-passthrough'",
        "OVMF_VARS.ms.fd",
        "<memballoon model='none'/>",
        "<model type='e1000e'/>",
        "bus='sata'",
        "name='topoext'",
        "<topology sockets='1' dies='1' cores='6' threads='2'/>",
    ] {
        assert!(xml.contains(wanted), "{wanted} missing:\n{xml}");
    }
    assert!(!xml.contains("virtio"), "{xml}");
    assert!(!xml.contains("cdrom"), "{xml}");
}

#[test]
fn the_card_goes_unmanaged_and_pads_with_it() {
    let xml = xml(&spec(Screen::LookingGlass, false));
    assert!(xml.contains("managed='no'"));
    assert!(xml.contains("bus='0x01' slot='0x00' function='0x1'"));
    assert!(xml.contains("<vendor id='0x045e'/>"));
}

#[test]
fn looking_glass_gets_its_memory_and_spice_and_a_monitor_gets_evdev() {
    let lg = xml(&spec(Screen::LookingGlass, false));
    assert!(
        lg.contains("<shmem name='looking-glass'>")
            && lg.contains("type='spice'")
            && !lg.contains("evdev")
    );
    let monitor = xml(&spec(Screen::Monitor, false));
    assert!(!monitor.contains("shmem") && !monitor.contains("spice"));
    assert!(monitor.contains("grabToggle='ctrl-ctrl'"));
}

#[test]
fn installing_adds_a_screen_and_the_cd() {
    let xml = xml(&spec(Screen::LookingGlass, true));
    assert!(xml.contains("<model type='vga'/>"));
    assert!(xml.contains("volume='losos-gaming-windows.iso'"));
    assert!(xml.contains("installing='yes'"));
}

#[test]
fn what_was_recorded_is_read_back() {
    let xml = xml(&spec(Screen::Monitor, true));
    assert_eq!(
        recorded(&xml),
        Recorded {
            os: Some(Os::Windows),
            screen: Some(Screen::Monitor),
            installing: Some(true),
        }
    );
}

fn linux() -> Spec {
    Spec {
        os: Os::Linux,
        screen: Screen::Monitor,
        ..spec(Screen::Monitor, true)
    }
}

#[test]
fn the_linux_machine_has_an_iommu_and_no_hyperv() {
    let xml = xml(&linux());
    for wanted in [
        "<iommu model='intel'>",
        "caching_mode='on'",
        "<ioapic driver='qemu'/>",
        "<hidden state='on'/>",
        "<smbios mode='host'/>",
        "<tpm model='tpm-crb'>",
        "secure='yes'",
        "OVMF_VARS.ms.fd",
        "<pm:system>linux</pm:system>",
        "os='linux'",
        "<clock offset='utc'>",
        "managed='no'",
        "grabToggle='ctrl-ctrl'",
    ] {
        assert!(xml.contains(wanted), "{wanted} missing:\n{xml}");
    }
    assert!(
        !xml.contains("hyperv") && !xml.contains("LososGaming"),
        "{xml}"
    );
    assert!(!xml.contains("virtio"), "{xml}");
    // The iommu sits among the devices.
    assert!(xml.find("<iommu").unwrap() > xml.find("<devices>").unwrap());
}

#[test]
fn windows_has_no_iommu() {
    let xml = xml(&spec(Screen::LookingGlass, false));
    assert!(!xml.contains("iommu") && !xml.contains("ioapic"), "{xml}");
    assert!(xml.contains("<pm:system>windows</pm:system>"));
    assert!(xml.contains("hypervclock"));
}

#[test]
fn the_linux_machine_is_read_back_as_linux() {
    let xml = xml(&linux());
    assert_eq!(recorded(&xml).os, Some(Os::Linux));
}

#[test]
fn the_keeper_takes_every_kind_and_asks_about_what_is_the_computers() {
    let asked = |spec: &Spec| -> Vec<String> {
        let proposal = Keeper::default().propose(&xml(spec)).unwrap();
        assert!(proposal.wants().reserved().is_empty());
        proposal.wants().given().iter().cloned().collect()
    };
    let shared = "the memory /dev/shm/looking-glass";
    let parts = [
        "the PC's serial numbers",
        "the USB device 045e:0b12",
        "the device 0000:01:00.0",
        "the device 0000:01:00.1",
    ];
    for installing in [true, false] {
        let window = asked(&spec(Screen::LookingGlass, installing));
        assert_eq!(window[..4], parts);
        assert_eq!(window[4..], [shared]);
        let monitor = asked(&spec(Screen::Monitor, installing));
        assert!(parts.iter().all(|part| monitor.iter().any(|a| a == part)));
        assert!(monitor.iter().any(|a| a.contains("usb-kbd-event-kbd")));
    }
    assert!(asked(&linux()).iter().any(|a| a == parts[2]));
}
