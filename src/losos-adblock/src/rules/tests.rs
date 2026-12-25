use super::*;

fn block(name: &str, subdomains: bool) -> Rule {
    Rule::Block {
        name: name.into(),
        subdomains,
    }
}

fn allow(name: &str, subdomains: bool) -> Rule {
    Rule::Allow {
        name: name.into(),
        subdomains,
    }
}

#[test]
fn reads_the_three_formats() {
    assert_eq!(
        parse_line("||ads.example.com^"),
        Some(block("ads.example.com", true))
    );
    assert_eq!(
        parse_line("||Ads.Example.com^$important"),
        Some(block("ads.example.com", true))
    );
    assert_eq!(
        parse_line("0.0.0.0 tracker.example.net"),
        Some(block("tracker.example.net", false))
    );
    assert_eq!(
        parse_line("127.0.0.1\tt.example.org # why"),
        Some(block("t.example.org", false))
    );
    assert_eq!(
        parse_line("metrics.example.io"),
        Some(block("metrics.example.io", false))
    );
    assert_eq!(
        parse_line("@@||cdn.example.com^"),
        Some(allow("cdn.example.com", true))
    );
    assert_eq!(
        parse_line("|https://ads.example.com/"),
        Some(block("ads.example.com", false))
    );
}

#[test]
fn leaves_browser_rules_to_the_browser() {
    for line in [
        "||example.com/ads/*",
        "||example.com^$third-party",
        "||example.com^$script,domain=foo.com",
        "/banner/*/ad_",
        "example.com##.ad",
        "##.sponsored",
        "! comment",
        "# comment",
        "[Adblock Plus 2.0]",
        "192.168.1.10 nas.home.example",
        "0.0.0.0 localhost",
        "0.0.0.0 0.0.0.0",
        "||*.example.com^",
        "||1.2.3.4^",
    ] {
        assert_eq!(parse_line(line), None, "{line}");
    }
}

#[test]
fn blocks_subdomains_only_for_tree_rules() {
    let list = Blocklist::read("||ads.example.com^\n0.0.0.0 t.example.net\n");
    assert_eq!(
        list.verdict("x.ads.example.com"),
        Verdict::Blocked("ads.example.com".into())
    );
    assert_eq!(
        list.verdict("ads.example.com."),
        Verdict::Blocked("ads.example.com".into())
    );
    assert_eq!(
        list.verdict("t.example.net"),
        Verdict::Blocked("t.example.net".into())
    );
    assert_eq!(list.verdict("x.t.example.net"), Verdict::Unlisted);
    assert_eq!(list.verdict("example.com"), Verdict::Unlisted);
}

#[test]
fn exemptions_win() {
    let list = Blocklist::read("||example.com^\n@@||good.example.com^\n");
    assert_eq!(
        list.verdict("a.good.example.com"),
        Verdict::Allowed("good.example.com".into())
    );
    assert_eq!(
        list.verdict("bad.example.com"),
        Verdict::Blocked("example.com".into())
    );
}

#[test]
fn round_trips() {
    let list = Blocklist::read("||a.example^\nb.example\n@@||c.example^\n");
    let again = Blocklist::read(&list.write());
    assert_eq!(again.len(), 2);
    assert_eq!(
        again.verdict("x.a.example"),
        Verdict::Blocked("a.example".into())
    );
    assert_eq!(again.verdict("x.b.example"), Verdict::Unlisted);
    assert_eq!(
        again.verdict("c.example"),
        Verdict::Allowed("c.example".into())
    );
}

#[test]
fn an_exact_exemption_leaves_the_subdomains_blocked() {
    assert_eq!(
        parse_line("@@|https://example.com^"),
        Some(allow("example.com", false))
    );
    let list = Blocklist::read("||example.com^\n@@|https://example.com^\n");
    for list in [&list, &Blocklist::read(&list.write())] {
        assert_eq!(
            list.verdict("example.com"),
            Verdict::Allowed("example.com".into())
        );
        assert_eq!(
            list.verdict("ads.example.com"),
            Verdict::Blocked("example.com".into())
        );
    }
}
