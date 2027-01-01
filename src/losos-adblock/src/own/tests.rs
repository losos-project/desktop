use super::*;

#[test]
fn an_exception_is_kept_once_and_taken_back() {
    let text = Own::Allow.changed("# mine\n", &["add", "Shop.Example.com."]);
    let text = text.unwrap();
    assert_eq!(text, "# mine\nshop.example.com\n");
    let again = Own::Allow.changed(&text, &["add", "shop.example.com"]);
    assert_eq!(again.unwrap(), text);
    let gone = Own::Allow.changed(&text, &["remove", "SHOP.example.com"]);
    assert_eq!(gone.unwrap(), "# mine\n");
    assert!(Own::Allow
        .changed("", &["remove", "shop.example.com"])
        .is_err());
}

#[test]
fn servers_leave_the_mode_alone() {
    let text = "strict\ntls://dns.test 10.0.0.1\n";
    // Its addresses are replaced, not listed twice.
    let changed = Own::Server.changed(text, &["add", "tls://dns.test", "10.0.0.2", "10.0.0.3"]);
    assert_eq!(
        changed.unwrap(),
        "strict\ntls://dns.test 10.0.0.2 10.0.0.3\n"
    );
    let gone = Own::Server.changed(text, &["remove", "tls://dns.test"]);
    assert_eq!(gone.unwrap(), "strict\n");
    assert!(Own::Server.changed(text, &["remove", "strict"]).is_err());
}

#[test]
fn what_would_not_work_is_refused() {
    for (own, entry) in [
        (Own::Allow, "com"),
        (Own::Allow, "shop.example.com ads.example.com"),
        (Own::Allow, "shop.example.com\nads.example.com"),
        (Own::List, "http://lists.test/list.txt"),
        (Own::List, "/home/alice/list.txt"),
        (Own::List, "https://"),
        (Own::List, "https://lists.test/list.txt#part"),
        (Own::Server, "tls://dns.test"),
        (Own::Server, "off"),
        (Own::Server, "tls://dns.test 10.0.0.1\noff"),
    ] {
        assert!(own.changed("", &["add", entry]).is_err(), "{entry}");
    }
    assert!(Own::List.changed("", &["add"]).is_err());
    assert!(Own::List
        .changed("", &["replace", "https://lists.test/a"])
        .is_err());
}

#[test]
fn entries_are_read_where_the_blockers_read_them() {
    let root = std::env::temp_dir().join(format!("losos-adblock-own-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let paths = Paths {
        config: root.join("etc"),
        state: root.join("state"),
    };
    // The folder of downloads, which every computer has within minutes.
    let own = "https://lists.test/mine.txt";
    let copy = paths.state.join("lists").join(lists::slug(own));
    fs::create_dir_all(paths.state.join("lists")).unwrap();
    let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    let _ = Own::run(&paths, &words(&["list", "add", own])).unwrap();
    assert_eq!(Own::List.note(&paths, own), " (not downloaded)");
    fs::write(copy.with_extension("txt"), "||ads.test^\n||shop.test^\n").unwrap();
    assert_eq!(Own::List.note(&paths, own), "");
    let _ = Own::run(&paths, &words(&["allow", "add", "shop.test"])).unwrap();
    lists::compile(&paths).unwrap();
    let dns = fs::read_to_string(paths.dns()).unwrap();
    let dns = rules::Blocklist::read(&dns);
    assert!(matches!(
        dns.verdict("ads.test"),
        rules::Verdict::Blocked(_)
    ));
    assert!(matches!(
        dns.verdict("shop.test"),
        rules::Verdict::Allowed(_)
    ));
    fs::remove_dir_all(&root).unwrap();
}
