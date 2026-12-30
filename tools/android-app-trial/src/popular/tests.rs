use super::*;

#[test]
fn a_download_names_its_app() {
    let package = Popular::package("/repo/org.a_b.c_1022.apk");
    assert_eq!(package, Some("org.a_b.c"));
    for other in ["/F-Droid.apk", "/repo/index-v2.json", "/repo/a_b.apk"] {
        assert_eq!(Popular::package(other), None);
    }
}

#[test]
fn the_stores_take_turns_and_an_app_is_taken_once() {
    let counts = |apps: &[(&str, u64)]| -> BTreeMap<String, u64> {
        apps.iter().map(|(id, n)| ((*id).to_owned(), *n)).collect()
    };
    let listed = ["a", "b", "c"].map(str::to_owned).into();
    let popular = Popular {
        stores: vec![
            Popular::ranked("fdroid", &counts(&[("a", 1), ("b", 9), ("x", 99)]), &listed),
            Popular::ranked("izzy", &counts(&[("b", 9), ("c", 1)]), &listed),
        ],
    };
    let apps = popular.first(4, &["play/z"]);
    assert_eq!(apps, ["play/z", "fdroid/b", "fdroid/a", "izzy/c"]);
    assert_eq!(popular.first(2, &["play/z"]).len(), 2);
}
