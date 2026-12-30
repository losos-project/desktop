use super::*;

#[test]
fn an_app_the_pixel_stopped_under_is_not_known() {
    let trial = Trial::untried("fdroid/org.example", "the Pixel stopped".to_owned());
    assert_eq!(trial.outcome(), Outcome::Untested);
    assert!(!trial.wavers());
}
