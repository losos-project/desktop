//! When the question comes with the status.

use super::*;
use crate::status::State;

#[test]
fn asks_before_the_first_setup_and_for_the_other_system() {
    let asks = |state, choice| {
        let status = Status::new(state, "").choosing(choice);
        Asked::with(status, choice, true).question.is_some()
    };
    assert!(asks(State::New, Choice::Open));
    assert!(asks(State::SettingUp, Choice::Open));
    assert!(asks(State::Off, Choice::PureDarwin));
    assert!(!asks(State::Running, Choice::PureDarwin));
    assert!(!asks(State::New, Choice::Unasked));
}

#[test]
fn prints_the_question_beside_the_status() {
    let print = |choice, kvm| Asked::with(Status::new(State::New, ""), choice, kvm).json();
    assert_eq!(
        print(Choice::Unasked, true),
        r#"{"state":"new","detail":""}"#
    );
    let line = print(Choice::Open, false);
    let start = r#"{"state":"new","detail":"","question":{"title":"This PC is not a Mac","text":"#;
    assert!(line.starts_with(start), "{line}");
    let end = r#""answers":[{"id":"puredarwin","label":"Use PureDarwin"}]}}"#;
    assert!(line.ends_with(end), "{line}");
}
