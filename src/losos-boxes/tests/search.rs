//! The searches a box is asked for, and the rows its answers become.

use losos_boxes::{box_name, text_hits, text_paths};
use serde_json::{json, Value};

#[test]
fn asks_both_apps_with_the_text_encoded() {
    assert_eq!(
        text_paths("rent & milk/ä"),
        [
            (
                "cloud",
                "/api/cloud/text?q=rent%20%26%20milk%2F%C3%A4&limit=5".to_owned()
            ),
            (
                "git",
                "/api/repos/text?q=rent%20%26%20milk%2F%C3%A4&limit=5".to_owned()
            ),
        ]
    );
}

#[test]
fn names_the_box_after_its_host() {
    assert_eq!(box_name("http://mattbox.local"), "mattbox");
    assert_eq!(box_name("https://mattbox.local:8443/"), "mattbox");
    assert_eq!(box_name("https://box.example.org"), "box.example.org");
}

#[test]
fn a_cloud_hit_opens_its_folder() {
    let answer = json!({
        "available": true,
        "partial": false,
        "hits": [
            {"path": "Documents/Taxes 2026/budget.md", "snippet": ["the ", "rent", " is\n  due"]},
            {"path": "todo.txt", "snippet": ["", "rent"]},
            {"path": "", "snippet": []},
        ],
    });
    let hits = text_hits("http://mattbox.local/", "cloud", &answer);
    assert_eq!(hits.len(), 2);
    assert_eq!(
        hits[0],
        json!({
            "box": "mattbox",
            "app": "cloud",
            "title": "budget.md",
            "place": "LosOS Cloud › Documents/Taxes 2026",
            "snippet": "the rent is due",
            "url": "http://mattbox.local/cloud/files/Documents/Taxes%202026",
        })
    );
    assert_eq!(hits[1]["place"], "LosOS Cloud");
    assert_eq!(hits[1]["url"], "http://mattbox.local/cloud/files");
}

#[test]
fn a_git_hit_opens_the_line() {
    let answer = json!({
        "available": true,
        "hits": [
            {"owner": "notshared", "repo": "notes", "branch": "main",
             "path": "plans/rent.md", "line": 12, "snippet": ["pay ", "rent"]},
            {"owner": "x\"><script>", "repo": "notes", "branch": "main",
             "path": "a", "line": 1, "snippet": []},
            {"owner": "notshared", "repo": "notes", "branch": "main",
             "path": "a", "line": 0, "snippet": []},
        ],
    });
    let hits = text_hits("http://mattbox.local", "git", &answer);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["title"], "rent.md");
    assert_eq!(hits[0]["place"], "notshared/notes");
    assert_eq!(
        hits[0]["url"],
        "http://mattbox.local/repos/notshared/notes/src/branch/main/plans/rent.md#L12"
    );
}

#[test]
fn an_unavailable_search_has_no_hits() {
    let off = json!({"available": false, "reason": "noGit"});
    assert_eq!(
        text_hits("http://mattbox.local", "git", &off),
        [Value::Null; 0]
    );
    assert_eq!(
        text_hits("http://mattbox.local", "cloud", &json!("not json")),
        [Value::Null; 0]
    );
}
