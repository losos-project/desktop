//! Statuses from observations, without Podman or systemd.

use super::*;
use crate::{
    message::Message,
    observe::{Container, Unit},
};

fn fresh() -> Observed {
    Observed {
        kvm: true,
        container: Container::Missing,
        unit: Unit::Idle,
        set_up: false,
        choice: Choice::Unasked,
        pulled: None,
        disk: 0,
        problem: None,
    }
}

fn windows(observed: &Observed) -> Status {
    observed.status(Guest::Windows)
}

#[test]
fn a_setup_goes_through_its_steps() {
    let mut seen = fresh();
    assert_eq!(windows(&seen).state, State::New);

    seen.unit = Unit::Active;
    seen.pulled = Some(99_485_072);
    let status = windows(&seen);
    assert_eq!((status.step, status.percent), (Some(0), Some(49.9)));
    assert_eq!(
        status.detail,
        "Downloading the virtual machine: 99 MB of 198 MB"
    );

    let says = |html| Container::Says(Message::parse(html));
    seen.container = says("<p class=\"loading\">Downloading Windows 11 (45.5%)</p>");
    let status = windows(&seen);
    assert_eq!((status.step, status.percent), (Some(1), Some(45.5)));
    assert_eq!(status.detail, "Downloading Windows 11");

    seen.container = says("<p class=\"loading\">Writing overlay image</p>");
    assert_eq!(
        (windows(&seen).step, windows(&seen).percent),
        (Some(2), None)
    );

    seen.container = Container::Up;
    seen.disk = 8_100_000_000;
    let status = windows(&seen);
    assert_eq!((status.state, status.step), (State::SettingUp, Some(3)));
    assert!(status.detail.contains("8.1 GB"), "{}", status.detail);

    seen.container = Container::Ready;
    assert_eq!(windows(&seen).state, State::Running);
}

#[test]
fn a_windows_that_is_set_up_starts_and_stops() {
    let mut seen = Observed {
        set_up: true,
        ..fresh()
    };
    seen.container = Container::Stopped;
    assert_eq!(windows(&seen).state, State::Off);
    seen.container = Container::Up;
    assert_eq!(windows(&seen).state, State::Starting);
    assert_eq!(windows(&seen).step, None);
}

#[test]
fn a_setup_that_gave_up_says_why() {
    let mut seen = fresh();
    seen.unit = Unit::Failed;
    seen.problem = Some("There is no internet connection.".into());
    let status = windows(&seen);
    assert_eq!(status.state, State::Failed);
    assert_eq!(status.detail, "There is no internet connection.");

    seen.container = Container::Stopped;
    seen.problem = None;
    assert!(windows(&seen).detail.contains("stopped before"));

    // Down for as long as Podman takes to start it again.
    seen.unit = Unit::Active;
    assert_eq!(windows(&seen).state, State::SettingUp);
}

#[test]
fn a_full_disk_is_said_and_not_waited_for() {
    let mut seen = Observed {
        container: Container::Full,
        unit: Unit::Active,
        ..fresh()
    };
    let status = windows(&seen);
    assert_eq!(status.state, State::Failed);
    assert!(status.detail.contains("disk is full"), "{}", status.detail);

    // One that was set up long ago says so too, rather than that it starts.
    seen.set_up = true;
    assert_eq!(windows(&seen).state, State::Failed);
}

#[test]
fn a_macos_without_its_disk_is_slow_before_it_has_failed() {
    let mut seen = Observed {
        container: Container::Stuck,
        unit: Unit::Active,
        ..fresh()
    };
    for (set_up, slow) in [(false, State::SettingUp), (true, State::Starting)] {
        seen.set_up = set_up;
        seen.container = Container::Seeking;
        let status = seen.status(Guest::Macos);
        assert_eq!(status.state, slow);
        assert!(status.detail.contains("still looking"));

        seen.container = Container::Stuck;
        let status = seen.status(Guest::Macos);
        assert_eq!(status.state, State::Failed);
        assert!(status.detail.contains("the disk it starts from"));
    }
}

#[test]
fn needs_kvm_and_an_answer_for_macos() {
    let mut seen = Observed {
        choice: Choice::Open,
        unit: Unit::Active,
        ..fresh()
    };
    let status = seen.status(Guest::Macos);
    assert_eq!((status.state, status.step), (State::SettingUp, None));
    assert!(status.detail.starts_with("Waiting for your answer"));

    // PureDarwin, the card's other button, runs without KVM.
    seen.kvm = false;
    seen.unit = Unit::Failed;
    assert_eq!(seen.status(Guest::Macos).state, State::New);

    seen.choice = Choice::MacOs;
    let status = seen.status(Guest::Macos).choosing(seen.choice);
    assert_eq!((status.state, status.choice), (State::Unsupported, true));
}

#[test]
fn offers_the_other_system_only_while_nothing_runs() {
    let offers = |state, choice| Status::new(state, "").choosing(choice).choice;
    assert!(offers(State::Off, Choice::PureDarwin));
    assert!(!offers(State::Running, Choice::PureDarwin));
    assert!(!offers(State::New, Choice::Open));
    assert!(!offers(State::Off, Choice::Unasked));
}

#[test]
fn prints_what_derisk_reads() {
    let status = Status::at(
        Guest::Windows,
        Stage::Download,
        "Downloading Windows 11",
        Some(45.5),
    );
    assert_eq!(
        serde_json::to_string(&status).unwrap(),
        r#"{"state":"setting-up","detail":"Downloading Windows 11","percent":45.5,"step":1,"steps":["Get the virtual machine","Download Windows","Prepare the installer","Install Windows"]}"#
    );
    assert_eq!(
        serde_json::to_string(&Status::new(State::Off, "")).unwrap(),
        r#"{"state":"off","detail":""}"#
    );
}
