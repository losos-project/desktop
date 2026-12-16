use crate::{
    Definition, DiskFormat, Firmware, Label, Media, Names, Source, Spec, System, Template,
    VolumeXml,
};

fn template(firmware: Firmware) -> Template {
    Template {
        name: "losos-guest".into(),
        digest: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
        image: "/usr/share/losos/machines/losos-guest.qcow2".into(),
        format: DiskFormat::Qcow2,
        file_size: 1 << 30,
        disk_size: 8 << 30,
        firmware,
    }
}

fn spec(arch: &str, kvm: bool, source: Source) -> Spec {
    Spec {
        name: "work".into(),
        label: Label::Blue,
        source,
        disk_size: 32 << 30,
        memory_mib: 2048,
        cpus: 2,
        kvm,
        arch: arch.into(),
        render_node: None,
    }
}

fn cd(name: &str) -> Media {
    Media {
        name: name.into(),
        digest: "ab".repeat(32),
        image: format!("/tmp/{name}.iso").into(),
        file_size: 2048,
    }
}

fn render(spec: &Spec) -> miette::Result<String> {
    Definition {
        spec,
        disk: &Names::disk(&spec.name),
    }
    .render()
}

#[test]
fn volumes_are_named_by_what_is_in_them() {
    let t = template(Firmware::Uefi);
    assert_eq!(
        Names::template(&t),
        "pm-template-losos-guest-0123456789abcdef.qcow2"
    );
    assert_eq!(
        Names::media(&cd("win11")),
        "pm-media-win11-abababababababab.iso"
    );
    assert_eq!(Names::disk("work"), "pm-machine-work.qcow2");
}

#[test]
fn the_definition_carries_the_label_vsock_and_agent() {
    let xml = render(&spec(
        "x86_64",
        true,
        Source::Template(template(Firmware::Uefi)),
    ))
    .unwrap();
    for expected in [
        "<domain type='kvm'>",
        "<name>work</name>",
        "<title>blue, from losos-guest</title>",
        "<pm:label>blue</pm:label>",
        "<pm:template name='losos-guest' digest='0123456789abcdef",
        "<os firmware='efi'>",
        "<feature enabled='no' name='secure-boot'/>",
        "<type arch='x86_64' machine='q35'>hvm</type>",
        "<cpu mode='host-passthrough'/>",
        "<source pool='default' volume='pm-machine-work.qcow2'/>",
        "<source network='default'/>",
        "name='org.qemu.guest_agent.0'",
        "<cid auto='yes'/>",
        "<memory unit='MiB'>2048</memory>",
        "<vcpu>2</vcpu>",
        "<controller type='usb' model='none'/>",
    ] {
        assert!(xml.contains(expected), "{expected} in\n{xml}");
    }
    assert!(
        !xml.contains("<graphics"),
        "a template machine has no screen"
    );
    // An XML comment cannot hold `--`.
    for comment in xml.split("<!--").skip(1) {
        let body = comment.split("-->").next().unwrap();
        assert!(!body.contains("--"), "{body}");
    }
    roxmltree::Document::parse(&xml).unwrap();
}

#[test]
fn a_bios_template_and_a_machine_without_kvm() {
    let mut spec = spec("x86_64", false, Source::Template(template(Firmware::Bios)));
    let xml = render(&spec).unwrap();
    assert!(xml.contains("<os>") && xml.contains("<domain type='qemu'>"));
    assert!(xml.contains("<cpu mode='maximum'/>"));
    spec.arch = "aarch64".into();
    assert!(render(&spec).is_err(), "no BIOS on arm64");
    spec.arch = "riscv64".into();
    assert!(render(&spec).is_err());
}

#[test]
fn a_gpu_gives_a_template_machine_virgl() {
    let mut spec = spec("aarch64", true, Source::Template(template(Firmware::Uefi)));
    spec.render_node = Some("/dev/dri/renderD128".into());
    let xml = render(&spec).unwrap();
    assert!(xml.contains("<gl rendernode='/dev/dri/renderD128'/>"));
    assert!(xml.contains("<gic version='3'/>") && xml.contains("machine='virt'"));
    roxmltree::Document::parse(&xml).unwrap();
}

#[test]
fn a_windows_installer_gets_cds_a_screen_a_tpm_and_no_vsock() {
    let source = Source::Installer {
        system: System::Windows,
        media: vec![cd("win11"), cd("windows-tools")],
    };
    let xml = render(&spec("x86_64", true, source)).unwrap();
    for expected in [
        "<title>blue, windows from win11</title>",
        "<pm:system>windows</pm:system>",
        "<pm:media name='win11' digest='abab",
        "volume='pm-media-win11-abababababababab.iso'",
        "<target dev='sda' bus='sata'/>",
        "<target dev='sdb' bus='sata'/>",
        "<boot order='1'/>",
        "<boot order='2'/>",
        "<tpm model='tpm-crb'>",
        "<hyperv mode='custom'>",
        "<clock offset='localtime'>",
        "name='hypervclock'",
        "<graphics type='spice'>",
        "<controller type='usb' model='qemu-xhci'/>",
    ] {
        assert!(xml.contains(expected), "{expected} in\n{xml}");
    }
    assert!(!xml.contains("<vsock"));
    assert_eq!(xml.matches("<boot order='2'/>").count(), 1);
    roxmltree::Document::parse(&xml).unwrap();
}

#[test]
fn an_installer_needs_a_cd_and_windows_needs_x86() {
    let none = Source::Installer {
        system: System::Linux,
        media: vec![],
    };
    assert!(render(&spec("x86_64", true, none)).is_err());
    let windows = Source::Installer {
        system: System::Windows,
        media: vec![cd("w")],
    };
    assert!(render(&spec("aarch64", true, windows)).is_err());
}

#[test]
fn volumes_are_described_for_libvirt() {
    let plain = VolumeXml::plain("a&b", 1024, DiskFormat::Raw);
    assert!(plain.contains("<name>a&amp;b</name>"));
    assert!(plain.contains("<capacity unit='bytes'>1024</capacity>"));
    assert!(plain.contains("<format type='raw'/>"));
    let layer = VolumeXml::layer("d.qcow2", 99, "/var/lib/t.qcow2", DiskFormat::Qcow2);
    assert!(layer.contains("<path>/var/lib/t.qcow2</path>"));
    assert!(layer.contains("<backingStore>"));
    roxmltree::Document::parse(&layer).unwrap();
}
