//! The question and what is kept of its answer.

use super::*;

#[test]
fn offers_macos_only_where_it_can_run() {
    let with_kvm = Choice::question(true);
    assert_eq!(with_kvm.answer("macos"), Some("macos"));
    assert_eq!(with_kvm.answer("puredarwin"), Some("puredarwin"));
    let without = Choice::question(false);
    assert_eq!(without.answer("macos"), None);
    assert_eq!(without.answer("puredarwin"), Some("puredarwin"));
}

#[test]
fn keeps_one_answer_at_a_time() {
    let folder = std::env::temp_dir().join(format!("losos-choice-{}", std::process::id()));
    let places = Places::under(&folder);
    assert_eq!(Choice::noted(&places), Choice::Open);
    for choice in [Choice::MacOs, Choice::PureDarwin, Choice::MacOs] {
        choice.keep(&places).unwrap();
        assert_eq!(Choice::noted(&places), choice);
    }
    places.forget(Choice::MacOs.note()).unwrap();
    assert_eq!(Choice::noted(&places), Choice::Open);
    std::fs::remove_dir_all(folder).unwrap();
}
