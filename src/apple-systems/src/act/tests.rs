use super::*;

#[test]
fn takes_a_file_and_an_address() {
    let act = Act::named(&["install", "app.ipa"]);
    assert_eq!(act, Some(Act::Install(PathBuf::from("app.ipa"))));
    assert_eq!(Act::named(&["install"]), None);
    assert_eq!(Act::named(&["dance"]), None);
}
