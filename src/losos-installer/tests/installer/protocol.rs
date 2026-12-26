//! The requests derisk sends and the events it reads.
use losos_installer::disks::Disk;
use losos_installer::install;
use losos_installer::serve::{self, Request};

#[test]
fn download_progress_is_the_last_percentage() {
    assert_eq!(
        serve::percent("Got 45% of https://example/usr.raw"),
        Some(0.45)
    );
    assert_eq!(serve::percent("10% then 100%"), Some(1.0));
    assert_eq!(serve::percent("no number here"), None);
    assert_eq!(serve::percent("Got % of it"), None);
    assert_eq!(serve::percent("250%"), None);
}

#[test]
fn requests_parse_and_name_a_device() {
    assert_eq!(
        serve::parse_request(r#"{"method":"disks"}"#),
        Ok(Request::Disks)
    );
    assert_eq!(
        serve::parse_request(r#"{"method":"install","disk":"/dev/vda"}"#),
        Ok(Request::Install(vec!["/dev/vda".into()], None))
    );
    assert_eq!(
        serve::parse_request(r#"{"method":"install","disk":"/dev/vda","pin":"246813"}"#),
        Ok(Request::Install(
            vec!["/dev/vda".into()],
            Some(install::Pin("246813".into()))
        ))
    );
    assert_eq!(
        serve::parse_request(r#"{"method":"reboot"}"#),
        Ok(Request::Reboot)
    );
    assert_eq!(
        serve::parse_request(r#"{"method":"power_off"}"#),
        Ok(Request::PowerOff)
    );
    assert!(serve::parse_request(r#"{"method":"install","disk":"vda"}"#).is_err());
    assert!(serve::parse_request(r#"{"method":"install"}"#).is_err());
    assert!(serve::parse_request(r#"{"method":"format"}"#).is_err());
    assert!(serve::parse_request("not json").is_err());
}

#[test]
fn report_requests_parse() {
    assert_eq!(
        serve::parse_request(r#"{"method":"report"}"#),
        Ok(Request::Report)
    );
    assert_eq!(
        serve::parse_request(r#"{"method":"report_send","note":"it froze"}"#),
        Ok(Request::ReportSend("it froze".into()))
    );
    assert_eq!(
        serve::parse_request(r#"{"method":"report_send"}"#),
        Ok(Request::ReportSend(String::new()))
    );
    assert_eq!(
        serve::parse_request(r#"{"method":"report_cancel"}"#),
        Ok(Request::ReportCancel)
    );
}

#[test]
fn steps_and_disks_as_derisk_reads_them() {
    use install::Step;
    // Without a PIN there is nothing to encrypt, and no such step.
    let plain = [Step::Partition, Step::Mount, Step::Download, Step::Finish];
    let steps = serve::steps_event(&plain);
    assert_eq!(steps["labels"].as_array().unwrap().len(), 4);
    let step = serve::step_event(&plain, Step::Download, Some(0.5));
    assert_eq!(step["index"], 2);
    assert_eq!(step["count"], 4);
    assert_eq!(step["fraction"], 0.5);
    assert!(serve::step_event(&plain, Step::Partition, None)["fraction"].is_null());
    let finish = serve::step_event(&Step::ALL, Step::Finish, None);
    assert_eq!((&finish["index"], &finish["count"]), (&6.into(), &7.into()));

    let disk = Disk {
        path: "/dev/vda".into(),
        name: "vda".into(),
        model: "QEMU".into(),
        size: 21_474_836_480,
        removable: false,
        rotational: false,
        seq: 0,
    };
    let event = serve::disks_event(&[disk]);
    assert_eq!(event["event"], "disks");
    assert_eq!(event["disks"][0]["path"], "/dev/vda");
    assert_eq!(event["disks"][0]["size"], 21_474_836_480u64);
}
