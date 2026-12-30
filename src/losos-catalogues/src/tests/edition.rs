use crate::edition::Edition;

struct Shown;

impl Shown {
    fn of<'a>(ids: &[&'a str], read: fn(&str) -> (String, Edition)) -> Vec<&'a str> {
        Edition::newest(ids.iter().map(|id| (read(id), *id)).collect())
    }
}

#[test]
fn winget_shows_one_version_of_each_app() {
    let shown = |ids| Shown::of(ids, Edition::winget);
    // The one without a number is the one that is kept up to date.
    assert_eq!(shown(&["A.App.2024", "A.App", "A.App.Beta"]), ["A.App"]);
    assert_eq!(shown(&["A.App.8", "A.App.10", "A.App.9"]), ["A.App.10"]);
    assert_eq!(shown(&["A.App.3_1", "A.App.3_12"]), ["A.App.3_12"]);
    // A beta is shown when there is nothing else.
    assert_eq!(shown(&["A.App.Nightly"]), ["A.App.Nightly"]);
    assert_eq!(shown(&["A.App.x86", "a.app"]), ["a.app"]);
    assert_eq!(shown(&["A.App.pt-BR", "A.App"]), ["A.App"]);
    // Another app of the same maker, and one that is called a number.
    let others = ["A.App", "A.App.Server", "A.7", "A.8"];
    assert_eq!(shown(&others), others);
}

#[test]
fn homebrew_shows_one_version_of_each_app() {
    let shown = |ids| Shown::of(ids, Edition::homebrew);
    assert_eq!(shown(&["app@4", "app", "app@nightly"]), ["app"]);
    assert_eq!(shown(&["app@4", "app@12"]), ["app@12"]);
}
