use super::Choice;

#[test]
fn only_the_new_switch_turned_on_counts() {
    for (settings, choice) in [
        ("", Choice::Leave),
        ("privacy.usage_ping = true\n", Choice::Leave),
        ("privacy.ping = false\n", Choice::Leave),
        ("privacy.ping = \n", Choice::Leave),
        ("privacy.ping_later = true\n", Choice::Leave),
        ("# privacy.ping = true\n", Choice::Leave),
        (
            "privacy.camera = false\nprivacy.ping = true\n",
            Choice::Count,
        ),
        ("privacy.ping=true", Choice::Count),
        ("privacy.ping = true\nprivacy.ping = false\n", Choice::Leave),
    ] {
        assert_eq!(Choice::of(settings), choice, "{settings:?}");
    }
}
