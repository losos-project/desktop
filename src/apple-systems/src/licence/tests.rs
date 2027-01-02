//! The question and its answers, given on the page.

use super::*;

#[test]
fn an_answer_on_the_page_settles_it() {
    let folder = std::env::temp_dir().join(format!("apple-licence-{}", std::process::id()));
    let places = Places::under(&folder);
    let asks = || Licence::question(System::Ios, &places).is_some();
    assert!(asks());
    assert_eq!(Licence::answer(System::Ios, &places, "no"), Ok(false));
    assert!(asks());
    assert_eq!(Licence::answer(System::Ios, &places, "yes"), Ok(true));
    assert!(!asks());
    // No card comes any more.
    assert_eq!(Licence::agree(System::Ios, &places), Ok(true));
    fs::remove_dir_all(folder).unwrap();
}
