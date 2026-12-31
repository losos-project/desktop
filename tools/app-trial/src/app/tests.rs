use super::App;

#[test]
fn an_id_has_no_text_in_it() {
    let named = |id: &str| App::named(id).is_named();
    assert!(named("com.github.wwmm.easyeffects") && named("org.a-b.C_1"));
    assert!(!named("") && !named("Paint") && !named("org.a.B\n## C") && !named("a.b](c)"));
}
