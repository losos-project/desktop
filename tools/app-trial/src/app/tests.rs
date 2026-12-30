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

#[test]
fn takes_the_newest_branch() {
    let all = "org.a.App\tstable\norg.winehq.Wine\tstable-25.08\norg.winehq.Wine\tstable-26.08\n";
    let newest = |id| Apps::newest_of(all, id);
    assert_eq!(
        newest("org.winehq.Wine").as_deref(),
        Some("app/org.winehq.Wine//stable-26.08")
    );
    assert_eq!(
        newest("org.a.App").as_deref(),
        Some("app/org.a.App//stable")
    );
    assert_eq!(newest("org.a"), None);
}
