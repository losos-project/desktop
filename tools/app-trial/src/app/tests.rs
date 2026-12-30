use super::{App, Apps};

#[test]
fn an_id_has_no_text_in_it() {
    let named = |id: &str| App::named(id).is_named();
    assert!(named("com.github.wwmm.easyeffects") && named("org.a-b.C_1"));
    assert!(!named("") && !named("Paint") && !named("org.a.B\n## C") && !named("a.b](c)"));
}

#[test]
fn sizes_are_flatpaks() {
    assert_eq!(Apps::megabytes("352.1\u{a0}MB"), 352);
    assert_eq!(Apps::megabytes("1.2 GB"), 1200);
    assert_eq!(Apps::megabytes("12 kB"), 0);
}
