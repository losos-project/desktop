use super::*;

#[test]
fn a_label_keeps_its_closing_zero() {
    let card = LoopbackControl::card_label(&"x".repeat(31)).unwrap();
    assert_eq!(card, *b"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\0");
    let error = LoopbackControl::card_label(&"x".repeat(32)).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
}
