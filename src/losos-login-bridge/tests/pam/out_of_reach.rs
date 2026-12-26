//! Logins while the box cannot be reached, which homed's record decides.

use super::*;

#[test]
fn falls_back_to_homed_only_for_someone_it_knows() {
    let j = joined();
    let mut screen = Screen {
        user: "ada",
        ..Screen::default()
    };
    let known = FakeHomes {
        known: Some(home(Some("office"))),
        ..FakeHomes::default()
    };
    let away = Outcome::Unreachable("no route to host".into());
    assert_eq!(
        run(Some(&j), &mut screen, &known, &away),
        Decision::StepAside
    );
    let stranger = FakeHomes::default();
    assert_eq!(
        run(Some(&j), &mut screen, &stranger, &away),
        Decision::Unavailable
    );
    assert!(screen.told[0].contains("cannot reach LosOS Login at mattbox.local"));
}

#[test]
fn someone_locked_between_logins_stays_out_while_the_box_is_away() {
    let j = joined();
    let mut screen = Screen {
        user: "ada",
        ..Screen::default()
    };
    let Known::Home(mut record) = home(Some("office")) else {
        unreachable!()
    };
    record.locked = true;
    let locked = FakeHomes {
        known: Some(Known::Home(record)),
        password: "new-secret",
        ..FakeHomes::default()
    };
    let away = Outcome::Unreachable("no route to host".into());
    assert_eq!(
        run(Some(&j), &mut screen, &locked, &away),
        Decision::Refused
    );
    assert!(screen.told[0].contains("ada is locked on this computer"));
    // Back in reach, the box decides, and updating the record unlocks it.
    assert_eq!(
        run(Some(&j), &mut screen, &locked, &Outcome::Accepted(ada())),
        Decision::Ready
    );
    assert_eq!(*locked.done.borrow(), ["update ada"]);
}
