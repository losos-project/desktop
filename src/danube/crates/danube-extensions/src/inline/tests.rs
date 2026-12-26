use super::*;

#[test]
fn writes_scripts_and_sheets_in() {
    let dir = std::env::temp_dir().join(format!("danube-inline-{}", std::process::id()));
    fs::create_dir_all(dir.join("overlay")).unwrap();
    fs::create_dir_all(dir.join("img")).unwrap();
    fs::write(dir.join("overlay/a.js"), "go('</script>')").unwrap();
    fs::write(
        dir.join("overlay/b.css"),
        "x{background:url(../img/p.png)} @font-face{src:url('../f.woff2')}",
    )
    .unwrap();
    fs::write(dir.join("img/p.png"), [1, 2, 3]).unwrap();
    let base = "chrome-extension://abc/";
    let html = r#"<html><head><script defer="defer" src="../overlay/a.js"></script><link href="b.css" rel="stylesheet"><script src="https://elsewhere/x.js"></script></head><body><p>hi</p></body></html>"#;
    let (page, hashes) = inline(html, &dir, base, "overlay/page.html");
    // The page's script and the swap of the sheets beside it.
    assert_eq!(hashes.len(), 2);
    assert!(page.starts_with("<html><head><script>(() => {"));
    // Deferred: after the body's content, escaped, and with its hash.
    assert!(page.contains("<p>hi</p><script>go('<\\/script>')</script></body>"));
    let code = "go('<\\/script>')";
    let expected = format!(
        "'sha256-{}'",
        base64::engine::general_purpose::STANDARD.encode(Sha256::digest(code))
    );
    assert_eq!(hashes[1], expected);
    assert!(page.contains("url(\"data:image/png;base64,AQID\")"));
    // A file the extension lacks stays as written.
    assert!(page.contains("url('../f.woff2')"));
    assert!(page.contains("\"chrome-extension://abc/overlay/b.css\":\"data:text/css;base64,"));
    // Another site's script stays as it was.
    assert!(page.contains(r#"<script src="https://elsewhere/x.js"></script>"#));
    // The static <link> became a <style>.
    assert!(!page.contains("<link"));
}

#[test]
fn hashes_join_script_src() {
    let sources = vec!["'sha256-x'".to_owned()];
    assert_eq!(
        allow_scripts("sandbox allow-scripts; script-src 'self'", &sources),
        "sandbox allow-scripts; script-src 'self' 'sha256-x'"
    );
    assert_eq!(
        allow_scripts("default-src 'self'", &sources),
        "default-src 'self' 'sha256-x'"
    );
    assert_eq!(allow_scripts("sandbox", &sources), "sandbox");
}

#[test]
fn references_stay_in_the_extension() {
    assert_eq!(
        resolve("chrome-extension://a/", "o/p.html", "../x.js").as_deref(),
        Some("x.js")
    );
    assert_eq!(
        resolve("chrome-extension://a/", "o/p.html", "/y/x.js").as_deref(),
        Some("y/x.js")
    );
    assert_eq!(
        resolve(
            "chrome-extension://a/",
            "o/p.html",
            "chrome-extension://a/z.js"
        )
        .as_deref(),
        Some("z.js")
    );
    assert_eq!(
        resolve("chrome-extension://a/", "o/p.html", "../../x.js"),
        None
    );
    assert_eq!(
        resolve("chrome-extension://a/", "o/p.html", "data:text/plain,x"),
        None
    );
}
