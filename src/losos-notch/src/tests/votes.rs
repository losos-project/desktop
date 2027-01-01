use crate::{
    notch::Seen::{self, None, Notch, Unsure},
    votes::Votes,
};

#[test]
fn four_pictures_have_to_agree() {
    let width = |seen: &[Seen]| Votes::from(seen.to_vec()).width();
    assert_eq!(width(&[]), 0);
    assert_eq!(width(&[None, Unsure, Notch(118), None]), 0);
    assert_eq!(width(&[Notch(118), Notch(120), Notch(115), None]), 0);
    assert_eq!(
        width(&[Notch(118), None, Notch(120), Notch(115), Unsure, Notch(121)]),
        120
    );
    // Four notches of four laptops.
    assert_eq!(width(&[Notch(60), Notch(118), Notch(160), Notch(220)]), 0);
}

#[test]
fn the_journal_says_what_was_seen() {
    let votes = Votes::from(vec![Notch(118), None]);
    assert_eq!(
        votes.to_string(),
        "1 of 2 pictures show a notch, so it has none."
    );
}
