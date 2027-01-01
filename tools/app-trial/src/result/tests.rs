use super::{Trial, Verdict};
use crate::{
    app::App,
    seen::{Opening, Outcome, Seen},
    way::Way,
};

/// What came of an app as LosOS opens it, and then on stock Flatpak.
fn trial(verdict: Verdict, ours: Outcome, stock: Outcome) -> Trial {
    let opening = |way, outcome| Opening::of(way, 1, Seen::new(outcome, Vec::new()));
    let openings = vec![opening(Way::Ours, ours), opening(Way::Stock, stock)];
    Trial::of(App::named("a"), verdict, 1, openings)
}

#[test]
fn an_app_that_only_stock_flatpak_opens_has_opened() {
    let ours = Verdict::Ours(Vec::new());
    assert!(trial(ours, Outcome::Ended, Outcome::Opened).opened());
    assert!(!trial(Verdict::Untested, Outcome::Ended, Outcome::Empty).opened());
}
