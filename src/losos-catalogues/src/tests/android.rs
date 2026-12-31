use serde_json::{Value, json};

use crate::{
    android::{choose::Version, entry::Entry},
    error::Error,
    scratch::Scratch,
    signer::Signer,
    tool::Tool,
};

struct Made;

impl Made {
    fn version(code: i64, abis: &[&str], sdk: u32) -> Value {
        json!({"file": {"name": format!("/{code}.apk"), "sha256": ""},
               "manifest": {"versionCode": code, "nativecode": abis,
                            "usesSdk": {"minSdkVersion": sdk}}})
    }

    fn best(versions: Value) -> Option<String> {
        let versions: Vec<Version> = serde_json::from_value(versions).unwrap();
        Version::best(versions.into_iter()).map(|version| version.path().to_owned())
    }

    /// A repository's `entry.jar`, signed as they are, and its key's digest.
    fn jar(scratch: &Scratch, entry: &str) -> (Vec<u8>, String) {
        let script = r#"
            cd "$1"; mkdir -p META-INF
            digest() { openssl dgst -sha256 -binary "$1" | openssl base64 -A; }
            printf 'Manifest-Version: 1.0\r\n\r\nName: entry.json\r\nSHA-256-Digest: %s\r\n\r\n' \
              "$(digest entry.json)" > META-INF/MANIFEST.MF
            printf 'Signature-Version: 1.0\r\nSHA-256-Digest-Manifest: %s\r\n\r\n' \
              "$(digest META-INF/MANIFEST.MF)" > META-INF/A.SF
            openssl req -x509 -newkey rsa:2048 -nodes -keyout key -out cert -subj /CN=a 2> req.log
            openssl cms -sign -binary -noattr -in META-INF/A.SF -signer cert -inkey key \
              -outform DER -out META-INF/A.RSA
            [ -z "$2" ] || printf '%s' "$2" > entry.json
            zip -q entry.jar entry.json META-INF/*
            openssl x509 -in cert -outform DER | openssl dgst -sha256 -r | cut -d ' ' -f 1"#;
        scratch
            .write("entry.json", br#"{"index":{"name":"/i.json","sha256":""}}"#)
            .unwrap();
        let folder = scratch.path("");
        let output = Tool::named("sh")
            .output(&["-c", script, "sh", &folder, entry])
            .unwrap();
        let digest = String::from_utf8(output).unwrap().trim().to_owned();
        (std::fs::read(scratch.path("entry.jar")).unwrap(), digest)
    }
}

#[test]
fn a_native_version_comes_before_a_newer_translated_one() {
    let versions = json!([
        Made::version(9, &["arm64-v8a"], 21),
        Made::version(8, &["x86_64", "arm64-v8a"], 21),
        Made::version(10, &["armeabi-v7a"], 21),
        Made::version(11, &[], 99),
    ]);
    assert_eq!(Made::best(versions).as_deref(), Some("/8.apk"));
    let arm = json!([Made::version(9, &["arm64-v8a"], 21)]);
    assert_eq!(Made::best(arm).as_deref(), Some("/9.apk"));
    assert_eq!(Made::best(json!([Made::version(1, &["mips"], 21)])), None);
}

#[test]
fn a_repository_is_known_by_its_key() {
    let scratch = Scratch::new("test-entry").unwrap();
    let (jar, key) = Made::jar(&scratch, "");
    assert_eq!(
        Entry::verified(&jar, &key, "A").unwrap().index_path(),
        "/i.json"
    );
    let other = "0".repeat(64);
    let refused = Entry::verified(&jar, &other, "A");
    assert!(matches!(refused, Err(Error::Signature("A"))));
}

#[test]
fn an_entry_changed_after_signing_is_refused() {
    let scratch = Scratch::new("test-changed").unwrap();
    let (jar, key) = Made::jar(&scratch, r#"{"index":{"name":"/x.json","sha256":""}}"#);
    let refused = Entry::verified(&jar, &key, "A");
    assert!(matches!(refused, Err(Error::Signature("A"))));
}

#[test]
fn an_app_signed_as_a_jar_alone_has_a_signer() {
    let scratch = Scratch::new("test-oldest").unwrap();
    let (_, key) = Made::jar(&scratch, "");
    let apk = scratch.path("entry.jar");
    assert_eq!(Signer::of(apk.as_ref()).unwrap().to_string(), key);
    // Another signature's file in it, which the block does not sign.
    let other = r#"cd "$1"; echo a >> META-INF/A.SF; zip -q entry.jar META-INF/A.SF"#;
    let folder = scratch.path("");
    Tool::named("sh")
        .output(&["-c", other, "sh", &folder])
        .unwrap();
    assert!(matches!(Signer::of(apk.as_ref()), Err(Error::NotSigned)));
    let empty = scratch.write("empty.apk", b"PK").unwrap();
    assert!(matches!(Signer::of(empty.as_ref()), Err(Error::NotSigned)));
}
