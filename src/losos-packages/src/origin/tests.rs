use super::*;

#[test]
fn an_app_is_known_by_its_sandbox() {
    let app = |info| Origin::in_sandbox(info);
    let known = app("[Application]\nname=org.example.App\n");
    assert!(matches!(known, Some(Origin::App(id)) if id.as_str() == "org.example.App"));
    assert_eq!(app("[Application]\nname=../x\n"), None);
    assert_eq!(app(""), None);
}
