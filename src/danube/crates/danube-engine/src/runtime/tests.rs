use super::api::API;
use super::contexts::origin_of;
use super::serve::split_uri;
use danube_extensions::mime::content_type;

#[test]
fn addresses_split() {
    assert_eq!(
        split_uri("chrome-extension://abc/popup/index.html?x=1#y"),
        Some(("abc", "popup/index.html"))
    );
    assert_eq!(split_uri("chrome-extension://abc"), Some(("abc", "")));
    assert_eq!(split_uri("https://a.example/"), None);
    assert_eq!(
        origin_of("chrome-extension://abc/x.html"),
        "chrome-extension://abc"
    );
}

#[test]
fn api_is_configured() {
    assert!(API.ends_with("})();\n"));
    assert!(API.contains("__DANUBE_CONFIG__"));
    assert_eq!(content_type("a/b.wasm"), "application/wasm");
}
