//! Frames as bytes and back.

use losos_tokens::{Frame, REPORT_LEN};

#[test]
fn service_frames_round_trip() {
    for frame in [
        Frame::Serves { port: 24727 },
        Frame::Stopped { port: 24727 },
    ] {
        let bytes = frame.encode();
        assert_eq!(Frame::read(&mut &bytes[..]).unwrap(), Some(frame));
    }
}

#[test]
fn frames_round_trip() {
    let frames = [
        Frame::Add {
            key: 3,
            vendor: 0x1050,
            product: 0x0407,
            name: "Yubico YubiKey OTP+FIDO+CCID".into(),
        },
        Frame::Remove { key: 3 },
        Frame::Report {
            key: 0,
            report: [7; REPORT_LEN],
        },
    ];
    let mut bytes = Vec::new();
    for f in &frames {
        bytes.extend(f.encode());
    }
    let mut reader = bytes.as_slice();
    for f in &frames {
        assert_eq!(Frame::read(&mut reader).unwrap().as_ref(), Some(f));
    }
    assert_eq!(Frame::read(&mut reader).unwrap(), None);
}

#[test]
fn a_short_report_is_not_a_frame() {
    let mut bytes = Frame::Report {
        key: 0,
        report: [0; REPORT_LEN],
    }
    .encode();
    bytes[2] = 10;
    bytes.truncate(14);
    assert!(Frame::read(&mut bytes.as_slice()).is_err());
}

#[test]
fn long_names_are_cut_on_a_character() {
    let name = "é".repeat(100);
    let Frame::Add { name: back, .. } = Frame::read(
        &mut Frame::Add {
            key: 0,
            vendor: 0,
            product: 0,
            name,
        }
        .encode()
        .as_slice(),
    )
    .unwrap()
    .unwrap() else {
        panic!()
    };
    assert_eq!(back, "é".repeat(63));
}
