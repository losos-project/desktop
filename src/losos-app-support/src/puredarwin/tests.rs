//! Statuses of `PureDarwin`, without systemd or its download.

use super::*;

fn seen(unit: Unit) -> PureDarwin {
    PureDarwin {
        unit,
        disk: false,
        making: false,
        downloaded: 0,
        answers: false,
    }
}

#[test]
fn its_setup_downloads_and_makes_a_disk() {
    assert_eq!(seen(Unit::Idle).status().state, State::New);
    let mut darwin = seen(Unit::Active);
    darwin.downloaded = 329_106_577;
    let status = darwin.status();
    assert_eq!((status.step, status.percent), (Some(0), Some(50.0)));
    assert_eq!(status.detail, "Downloading PureDarwin: 329 MB of 658 MB");

    darwin.downloaded = PureDarwin::BYTES;
    assert_eq!(darwin.status().detail, "Checking the download");

    darwin.making = true;
    let status = darwin.status();
    assert_eq!((status.step, status.percent), (Some(1), None));

    darwin.unit = Unit::Failed;
    assert_eq!(darwin.status().state, State::Failed);
}

#[test]
fn with_a_disk_it_is_off_starting_or_running() {
    let mut darwin = PureDarwin {
        disk: true,
        ..seen(Unit::Failed)
    };
    assert_eq!(darwin.status().state, State::Off);
    darwin.unit = Unit::Active;
    assert_eq!(darwin.status().state, State::Starting);
    darwin.answers = true;
    let status = darwin.status();
    assert_eq!(status.state, State::Running);
    assert_eq!(
        serde_json::to_string(&status).unwrap(),
        r#"{"state":"running","system":"puredarwin","detail":""}"#
    );
}
