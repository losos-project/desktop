//! Statuses from made-up observations; no systemd.

use super::*;

fn seen(setup: UnitState) -> Seen {
    Seen {
        setup,
        running: UnitState::Idle,
        is_set_up: false,
        question: None,
        has_screen: false,
        downloaded: 0,
        unpacked: None,
        problem: None,
    }
}

#[test]
fn a_setup_asks_downloads_and_unpacks() {
    let mut setup = seen(UnitState::Active);
    setup.question = Some(Question::new("This PC is not made by Apple", ""));
    let status = setup.clone().status(System::Ios);
    assert_eq!(status.state(), State::SettingUp);
    assert!(status.detail().contains("licence"));
    assert!(status.json().contains(r#""question":{"title":"This PC"#));

    setup.question = None;
    setup.downloaded = Firmware::of(System::Ios).bytes().div_ceil(2);
    let status = setup.setting_up(System::Ios);
    assert_eq!((status.step(), status.percent()), (Some(0), Some(50.0)));
    assert_eq!(
        status.detail(),
        "Downloading iOS from Apple: 5.4 GB of 10.8 GB"
    );

    setup.unpacked = Some(3_200_000_000);
    let status = setup.setting_up(System::Ios);
    assert_eq!((status.step(), status.percent()), (Some(1), None));
    assert_eq!(status.detail(), "Unpacking iOS: 3.2 GB so far");
}

#[test]
fn a_setup_that_failed_says_why() {
    assert_eq!(
        seen(UnitState::Idle).status(System::Watchos).state(),
        State::New
    );
    let failed = Seen {
        problem: Some("The disk is full".to_owned()),
        ..seen(UnitState::Failed)
    };
    let status = failed.status(System::Watchos);
    assert_eq!(
        (status.state(), status.detail()),
        (State::Failed, "The disk is full")
    );
}

#[test]
fn once_set_up_it_is_off_starting_or_running() {
    let ready = Seen {
        is_set_up: true,
        // One of before the setup that worked.
        problem: Some("The disk is full".to_owned()),
        ..seen(UnitState::Idle)
    };
    assert_eq!(ready.clone().status(System::Ipados).state(), State::Off);
    // The setup still has to tell that it is done.
    let telling = Seen {
        setup: UnitState::Active,
        ..ready.clone()
    };
    assert_eq!(telling.status(System::Ipados).state(), State::Off);
    let up = Seen {
        running: UnitState::Active,
        ..ready
    };
    assert_eq!(up.clone().status(System::Ipados).state(), State::Starting);
    let shown = Seen {
        has_screen: true,
        ..up
    };
    let status = shown.status(System::Ipados);
    assert_eq!(status.json(), r#"{"state":"running","detail":""}"#);
}
