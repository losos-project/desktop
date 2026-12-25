use super::compile::content_blockers;
use super::*;
use crate::rules::{self, Blocklist};

#[test]
fn slugs_are_safe_and_distinct() {
    let a = slug("https://easylist.to/easylist/easylist.txt");
    assert!(a.starts_with("easylist-to-easylist-easylist-txt-"));
    assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    assert_ne!(a, slug("https://easylist.to/easylist/easylist.txt?x"));
}

#[test]
fn converts_easylist_syntax() {
    let sets = content_blockers(
        "||ads.example.com^\n/banner/ad_\nexample.org##.sponsored\n",
        &[],
    );
    assert_eq!(sets.len(), 1);
    let rules: serde_json::Value = serde_json::from_str(&sets[0]).unwrap();
    let rules = rules.as_array().unwrap();
    assert!(rules.iter().any(|r| r["action"]["type"] == "block"));
    assert!(rules
        .iter()
        .any(|r| r["action"]["type"] == "css-display-none"));
}

#[test]
fn exceptions_end_every_set() {
    let allow = serde_json::json!({"trigger": {"url-filter": ".*"}, "action": {"type": "ignore-previous-rules"}});
    let sets = content_blockers("/banner/ad_\n@@||good.example^\n", &[allow]);
    assert_eq!(sets.len(), 1);
    let rules: serde_json::Value = serde_json::from_str(&sets[0]).unwrap();
    let rules = rules.as_array().unwrap();
    assert_eq!(rules[0]["action"]["type"], "block");
    let last_two: Vec<_> = rules[rules.len() - 2..]
        .iter()
        .map(|r| &r["action"]["type"])
        .collect();
    assert!(last_two.iter().all(|t| *t == "ignore-previous-rules"));
}

#[test]
fn compiles_from_disk() {
    let root = std::env::temp_dir().join(format!("losos-adblock-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = Paths {
        config: root.join("etc"),
        state: root.join("state"),
    };
    fs::create_dir_all(&paths.config).unwrap();
    let list = root.join("list.txt");
    fs::write(
        &list,
        "||ads.example.com^\n0.0.0.0 t.example.net\n/banner/ad_\n",
    )
    .unwrap();
    fs::write(paths.config.join("lists"), format!("{}\n", list.display())).unwrap();
    fs::write(paths.config.join("allow"), "good.ads.example.com\n").unwrap();
    compile(&paths).unwrap();
    let dns = Blocklist::read(&fs::read_to_string(paths.dns()).unwrap());
    assert!(matches!(
        dns.verdict("x.ads.example.com"),
        rules::Verdict::Blocked(_)
    ));
    assert!(matches!(
        dns.verdict("good.ads.example.com"),
        rules::Verdict::Allowed(_)
    ));
    let index = fs::read_to_string(paths.webkit().join("index")).unwrap();
    // The DNS half covers the two domain rules; only the URL rule is
    // left for WebKit, and the allow list ends its set.
    assert_eq!(index.lines().count(), 1);
    let set = fs::read_to_string(paths.webkit().join(format!("{index}.json"))).unwrap();
    let rules: serde_json::Value = serde_json::from_str(&set).unwrap();
    let rules = rules.as_array().unwrap();
    assert_eq!(rules[0]["action"]["type"], "block");
    assert_eq!(
        rules[rules.len() - 1]["action"]["type"],
        "ignore-previous-rules"
    );
    let _ = fs::remove_dir_all(&root);
}
