//! What a card says, without one on screen.

use super::*;

fn question() -> Question {
    Question::new("This PC is not made by Apple", "It breaks the licence.")
        .or("yes", "Set up iOS anyway")
}

#[test]
fn a_card_offers_every_answer_and_cancel() {
    assert_eq!(
        question().words("iOS"),
        [
            "--app-name=iOS",
            "--icon=computer",
            "--expire-time=0",
            "--print-id",
            "--action=yes=Set up iOS anyway",
            "--action=no=Cancel",
            "This PC is not made by Apple",
            "It breaks the licence.",
        ]
    );
}

#[test]
fn only_its_own_answers_go_on() {
    assert_eq!(question().answer("yes"), Some("yes"));
    assert_eq!(question().answer("no"), None);
    assert_eq!(question().answer(""), None);
}
