//! Statuses from made-up observations; no systemd.

use super::*;

impl Seen {
    fn made_up(setup: UnitState, running: UnitState) -> Self {
        Self {
            setup,
            running,
            is_set_up: false,
            has_disk: false,
            answers: false,
            downloaded: 0,
            problem: None,
        }
    }
}

#[test]
fn a_setup_downloads_and_gets_ready() {
    let mut setup = Seen::made_up(UnitState::Active, UnitState::Idle);
    setup.downloaded = Image::of(System::Ubuntu).bytes().div_ceil(2);
    let status = setup.setting_up(System::Ubuntu);
    assert_eq!((status.step(), status.percent()), (Some(0), Some(50.0)));
    assert_eq!(status.detail(), "Downloading Ubuntu: 201 MB of 403 MB");

    setup.has_disk = true;
    setup.running = UnitState::Active;
    let status = setup.status(System::Ubuntu);
    assert_eq!(status.state(), State::SettingUp);
    assert_eq!((status.step(), status.percent()), (Some(1), None));
}

#[test]
fn a_setup_that_failed_says_why() {
    let idle = Seen::made_up(UnitState::Idle, UnitState::Idle);
    assert_eq!(idle.clone().status(System::Fedora).state(), State::New);
    let failed = Seen {
        problem: Some("The disk is full".to_owned()),
        ..idle
    };
    let status = failed.status(System::Fedora);
    assert_eq!(status.state(), State::Failed);
    assert_eq!(status.detail(), "The disk is full");
}

#[test]
fn once_set_up_it_is_off_starting_or_running() {
    let ready = |running, answers| {
        let seen = Seen {
            is_set_up: true,
            answers,
            ..Seen::made_up(UnitState::Idle, running)
        };
        seen.status(System::Fedora).state()
    };
    assert_eq!(ready(UnitState::Idle, false), State::Off);
    assert_eq!(ready(UnitState::Failed, false), State::Off);
    assert_eq!(ready(UnitState::Active, false), State::Starting);
    assert_eq!(ready(UnitState::Active, true), State::Running);
}
