use crate::{Command, Firmware, Label, System};

fn parse(line: &str) -> miette::Result<Command> {
    Command::parse(line.split_whitespace().map(str::to_owned))
}

#[test]
fn the_simple_commands() {
    assert_eq!(parse("list").unwrap(), Command::List);
    assert_eq!(parse("start work").unwrap(), Command::Start("work".into()));
    assert_eq!(parse("stop work").unwrap(), Command::Stop("work".into()));
    assert_eq!(parse("kill work").unwrap(), Command::Kill("work".into()));
    assert_eq!(
        parse("screen work").unwrap(),
        Command::Screen("work".into())
    );
    assert_eq!(
        parse("remove work").unwrap(),
        Command::Remove("work".into())
    );
    for bad in ["", "start", "start a b", "list now", "frobnicate", "create"] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn create_from_a_template() {
    let line = "create work --image /i.qcow2 --label blue --memory=4096 --cpus 4 --disk 64 \
                --template-name base --firmware bios";
    let Command::Create(args) = parse(line).unwrap() else {
        panic!("create");
    };
    assert_eq!(args.name, "work");
    assert_eq!(args.image.as_deref(), Some("/i.qcow2".as_ref()));
    assert_eq!(args.label, Label::Blue);
    assert_eq!(
        (args.memory, args.cpus, args.disk),
        (Some(4096), Some(4), Some(64))
    );
    assert_eq!(args.template_name.as_deref(), Some("base"));
    assert_eq!(args.firmware, Some(Firmware::Bios));
}

#[test]
fn create_from_cds() {
    let line = "create win --installer /a.iso --installer /b.iso --system windows --tools /t.iso";
    let Command::Create(args) = parse(line).unwrap() else {
        panic!("create");
    };
    assert_eq!(args.installer.len(), 2);
    assert_eq!(args.system, Some(System::Windows));
    assert_eq!(args.tools.as_deref(), Some("/t.iso".as_ref()));
}

#[test]
fn options_that_cannot_go_together_are_refused() {
    for bad in [
        "create w",
        "create w --image /i --installer /c",
        "create w --installer /c --template-name x",
        "create w --installer /c --firmware bios",
        "create w --image /i --system windows",
        "create w --image /i --tools /t",
        "create w --image /i --label pink",
        "create w --image /i --memory many",
        "create w --image /i --unknown 1",
        "create w --image",
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn defaults_follow_the_system() {
    let dir = tempfile::tempdir().unwrap();
    let image = dir.path().join("t.img");
    std::fs::write(&image, [0u8; 512]).unwrap();
    let Command::Create(args) = parse(&format!("create w --image {}", image.display())).unwrap()
    else {
        panic!("create");
    };
    let spec = args.into_spec().unwrap();
    assert_eq!(
        (spec.memory_mib, spec.cpus, spec.disk_size),
        (2048, 2, 32 << 30)
    );
    let Command::Create(args) = parse("create Bad --image /x").unwrap() else {
        panic!("create");
    };
    assert!(args.into_spec().is_err());
}
