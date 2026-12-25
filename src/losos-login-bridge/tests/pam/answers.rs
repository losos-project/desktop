//! Logins that LosOS Login answers, and those that are not its to answer.

use super::*;

#[test]
fn steps_aside_where_it_has_no_say() {
    let homes = FakeHomes::default();
    let mut screen = Screen {
        user: "ada",
        ..Screen::default()
    };
    let yes = Outcome::Accepted(ada());
    assert_eq!(
        run(None, &mut screen, &homes, yes.clone()),
        Decision::StepAside
    );
    let j = joined();
    let local = FakeHomes {
        known: Some(home(None)),
        ..FakeHomes::default()
    };
    assert_eq!(
        run(Some(&j), &mut screen, &local, yes.clone()),
        Decision::StepAside
    );
    let system = FakeHomes {
        known: Some(Known::Other),
        ..FakeHomes::default()
    };
    assert_eq!(
        run(Some(&j), &mut screen, &system, yes.clone()),
        Decision::StepAside
    );
    let mut bad = Screen {
        user: "Ada;rm",
        ..Screen::default()
    };
    assert_eq!(run(Some(&j), &mut bad, &homes, yes), Decision::StepAside);
    assert!(homes.done.borrow().is_empty());
}

#[test]
fn makes_the_account_at_the_first_login() {
    let homes = FakeHomes::default();
    let mut screen = Screen {
        user: "ada",
        ..Screen::default()
    };
    let j = joined();
    assert_eq!(
        run(Some(&j), &mut screen, &homes, Outcome::Accepted(ada())),
        Decision::Ready
    );
    assert_eq!(*homes.done.borrow(), ["create ada new-secret"]);
    assert_eq!(screen.told, ["Setting up this computer for Ada Lovelace…"]);
}

#[test]
fn a_refusal_keeps_out_even_someone_it_knows() {
    let j = joined();
    let mut screen = Screen {
        user: "ada",
        ..Screen::default()
    };
    let known = FakeHomes {
        known: Some(home(Some("office"))),
        password: "new-secret",
        ..FakeHomes::default()
    };
    let no = Outcome::Refused("LosOS Login did not accept that name and password.".into());
    assert_eq!(run(Some(&j), &mut screen, &known, no), Decision::Refused);
    assert!(known.done.borrow().is_empty());
}

#[test]
fn rekeys_the_home_when_the_password_changed_at_the_box() {
    let j = joined();
    let homes = FakeHomes {
        known: Some(home(Some("office"))),
        password: "old-secret",
        ..FakeHomes::default()
    };
    let mut screen = Screen {
        user: "ada",
        answers: vec!["old-secret"],
        ..Screen::default()
    };
    assert_eq!(
        run(Some(&j), &mut screen, &homes, Outcome::Accepted(ada())),
        Decision::Ready
    );
    assert_eq!(
        *homes.done.borrow(),
        ["update ada", "passwd ada old-secret new-secret"]
    );
    let mut wrong = Screen {
        user: "ada",
        answers: vec!["guess"],
        ..Screen::default()
    };
    let homes = FakeHomes {
        known: Some(home(Some("office"))),
        password: "old-secret",
        ..FakeHomes::default()
    };
    assert_eq!(
        run(Some(&j), &mut wrong, &homes, Outcome::Accepted(ada())),
        Decision::Refused
    );
}
