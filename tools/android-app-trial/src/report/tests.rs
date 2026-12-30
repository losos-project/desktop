use super::*;
use crate::result::Opening;

fn trial(app: &str, version: &str, outcomes: &[Outcome]) -> Trial {
    let mut trial = Trial::new(app);
    trial.is_version(version.to_owned());
    for outcome in outcomes {
        let said = vec!["it says | `[a](http://b)`".to_owned()];
        trial.came_to(Opening::new(*outcome, 1, said));
    }
    trial
}

#[test]
fn the_stores_file_has_only_what_is_known() {
    let trials = [
        trial("fdroid/a", "1", &[Outcome::Opened]),
        trial("izzy/b", "2", &[Outcome::Ended, Outcome::Ended]),
        trial("play/c", "3", &[Outcome::Untested]),
        trial("fdroid/d", "4", &[Outcome::Empty, Outcome::Opened]),
    ];
    let store = serde_json::to_string(&Store::of(&trials)).unwrap();
    assert_eq!(
        store,
        r#"{"platform":"android","apps":{"fdroid/a":{"version":"1","works":true},"fdroid/d":{"version":"4","works":true},"izzy/b":{"version":"2","works":false,"why":"closes by itself"}}}"#
    );
    let page = Report {
        trials: trials.to_vec(),
    }
    .page()
    .unwrap();
    assert!(page.starts_with("2 of 3 apps open"), "{page}");
    assert!(page.contains("| izzy/b | 2 | `it says  [a](http://b)` |"));
    assert!(page.contains("| fdroid/d | 4 | opened at the second try |"));
}

#[test]
fn a_report_of_nothing_fails() {
    let folder = std::env::temp_dir().join(format!("android-app-trial-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    assert!(Report::read(&folder).is_err());
    let one = serde_json::to_vec(&trial("fdroid/a", "1", &[Outcome::Opened])).unwrap();
    fs::write(folder.join("a.json"), one).unwrap();
    assert_eq!(Report::read(&folder).unwrap().trials.len(), 1);
    fs::remove_dir_all(&folder).unwrap();
}
