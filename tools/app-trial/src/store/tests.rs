use super::Store;
use crate::result::Trial;

/// A result whose one opening came to `came`.
fn trial(id: &str, version: &str, verdict: &str, came: &str) -> Trial {
    let app = format!(
        r#"{{"id": "{id}", "version": "{version}", "commit": "", "runtime": "", "megabytes": 0}}"#
    );
    let opening = format!(
        r#"{{"way": "ours", "seconds": 1, "outcome": "{came}", "windows": [], "said": []}}"#
    );
    let json = format!(
        r#"{{"app": {app}, "verdict": {verdict}, "wavers": false,
            "install_seconds": 1, "openings": [{opening}]}}"#
    );
    serde_json::from_str(&json).unwrap()
}

#[test]
fn it_has_only_what_is_known() {
    let trials = [
        trial("a", "1", r#"{"is": "works"}"#, "opened"),
        trial("b", "2", r#"{"is": "ours", "of": ["allocator"]}"#, "ended"),
        trial("c", "3", r#"{"is": "untested"}"#, "ended"),
        trial("d", "", r#"{"is": "works"}"#, "opened"),
        trial("e", "5", r#"{"is": "ours", "of": []}"#, "broken"),
    ];
    let store = serde_json::to_string(&Store::of(&trials)).unwrap();
    assert_eq!(
        store,
        r#"{"platform":"linux","apps":{"a":{"version":"1","works":true},"b":{"version":"2","works":false,"why":"closes by itself"}}}"#
    );
}
