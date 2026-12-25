//! What a machine may ask of the desktop, and the links that open the Agent.

use losos_agent_machine::{agent_link, classify, is_web_url, Call, DESKTOP_METHODS};
use serde_json::{json, Value};

#[test]
fn desktop_tools_go_through() {
    let call = classify(r#"{"method":"screenshot","inline":true}"#);
    let Call::Desktop(line) = call else {
        panic!("refused: {call:?}")
    };
    let sent: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(sent, json!({"method": "screenshot", "inline": true}));
    for method in DESKTOP_METHODS {
        assert!(matches!(
            classify(&json!({"method": method}).to_string()),
            Call::Desktop(_)
        ));
    }
}

#[test]
fn the_rest_of_the_socket_is_refused() {
    for method in [
        "register_menu",
        "register_widget",
        "remove_widget",
        "register_palette",
        "register_tree",
        "choose",
        "tools",
    ] {
        assert!(
            matches!(
                classify(&json!({"method": method}).to_string()),
                Call::Refused(_)
            ),
            "{method}"
        );
    }
    assert!(matches!(classify("[]"), Call::Refused(_)));
    assert!(matches!(classify("{"), Call::Refused(_)));
    assert!(matches!(classify("{}"), Call::Refused(_)));
}

#[test]
fn a_doubled_method_is_sent_as_it_was_judged() {
    // serde_json keeps the last of a repeated key; whatever derisk
    // would make of the original, it gets one method, the judged one.
    let line = r#"{"method":"register_menu","method":"state"}"#;
    assert_eq!(
        classify(line),
        Call::Desktop(r#"{"method":"state"}"#.into())
    );
    let line = r#"{"method":"state","method":"register_menu"}"#;
    assert!(matches!(classify(line), Call::Refused(_)));
}

#[test]
fn only_web_links_open_on_the_desktop() {
    assert_eq!(
        classify(r#"{"method":"open_uri","uri":"https://claude.ai/oauth?x=1"}"#),
        Call::OpenUri("https://claude.ai/oauth?x=1".into())
    );
    assert!(is_web_url("HTTP://example.com"));
    for uri in [
        "file:///etc/shadow",
        "derisk-agent:ask?prompt=x",
        "javascript:alert(1)",
        "https://a b",
        "https://a\nb",
        "https:",
        "",
    ] {
        assert!(!is_web_url(uri), "{uri}");
    }
    assert!(matches!(
        classify(r#"{"method":"open_uri","uri":"file:///"}"#),
        Call::Refused(_)
    ));
    assert!(matches!(
        classify(r#"{"method":"open_uri"}"#),
        Call::Refused(_)
    ));
}

#[test]
fn launches_carry_agent_links_only() {
    assert_eq!(agent_link(""), Some(""));
    assert_eq!(
        agent_link("derisk-agent:ask?prompt=hi"),
        Some("derisk-agent:ask?prompt=hi")
    );
    assert_eq!(agent_link("--help"), None);
    assert_eq!(agent_link("mcp"), None);
    assert_eq!(agent_link("derisk-agent:ask\u{0}"), None);
}
