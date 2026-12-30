use std::{fs, io::Cursor, os::unix::fs::symlink, path::Path};

use serde_json::{Value, json};

use crate::{
    app::App, appgallery::AppGallery, digest::Digest, error::Error, locale::Locale,
    scratch::Scratch, signer::Signer, source::Source,
};

struct Made;

impl Made {
    fn card(price: &str) -> Value {
        json!({"appid": "C1", "package": "sk.a", "name": "A", "price": price, "size": 7,
               "sha256": "ab".repeat(32), "versionName": "1", "icon": "https://a/i"})
    }

    fn page(card: &Value) -> Value {
        json!({"layoutData": [
            {"dataList": [card]},
            {"dataList": [{"developer": "Bank", "appid": "C1"}]},
            {"dataList": [{"appIntro": "One\n\nTwo"}]},
            {"dataList": [{"images": ["https://a/1", "https://a/2"]}]},
            {"layoutName": "empty"}]})
    }

    fn with_length(bytes: &[u8]) -> Vec<u8> {
        let mut all = u32::try_from(bytes.len()).unwrap().to_le_bytes().to_vec();
        all.extend(bytes);
        all
    }

    /// An APK's end: the signatures, no contents, and a ZIP's last record.
    fn apk(certificate: &[u8]) -> Vec<u8> {
        let mut signed = Self::with_length(b"digests");
        signed.extend(Self::with_length(&Self::with_length(certificate)));
        let all = Self::with_length(&Self::with_length(&signed));
        let mut value = 0x7109_871a_u32.to_le_bytes().to_vec();
        value.extend(Self::with_length(&all));
        let size = u64::try_from(value.len()).unwrap();
        let whole = (size + 8 + 24).to_le_bytes();
        let mut apk = b"PK files".to_vec();
        apk.extend(whole);
        apk.extend(size.to_le_bytes());
        apk.extend(value);
        apk.extend(whole);
        apk.extend(b"APK Sig Block 42");
        let contents = u32::try_from(apk.len()).unwrap();
        apk.extend(b"PK\x05\x06");
        apk.extend([0; 12]);
        apk.extend(contents.to_le_bytes());
        apk.extend([0; 2]);
        apk
    }
}

#[test]
fn an_app_is_put_together_from_its_cards() {
    let app = AppGallery::app(&Made::page(&Made::card("0"))).unwrap();
    let xml = App::catalogue(Source::AppGallery, &[app]);
    assert!(xml.contains("<developer><name>Bank</name>"), "{xml}");
    assert_eq!(xml.matches("<screenshot>").count(), 2);
    assert!(xml.contains("<value key=\"losos::icon\">yes</value>"));
    assert!(!xml.contains("losos::price") && !xml.contains("losos::unchecked"));
    assert!(
        xml.contains("<value key=\"losos::package\">sk.a</value>"),
        "{xml}"
    );
    assert!(AppGallery::app(&json!({"layoutData": []})).is_none());
}

#[test]
fn a_paid_app_or_one_without_a_digest_is_not_downloaded() {
    let file = |card| AppGallery::file("C1", &Made::page(&card));
    assert_eq!(file(Made::card("0")).unwrap().size(), Some(7));
    assert!(matches!(
        file(Made::card("1.99")),
        Err(Error::Unsupported(_))
    ));
    let mut bare = Made::card("0");
    bare["sha256"] = json!("");
    assert!(file(bare).is_err());
}

#[test]
fn a_signers_certificate_is_found() {
    let apk = Made::apk(b"certificate");
    let found = Signer::certificate(&mut Cursor::new(&apk));
    assert_eq!(found, Some(Digest::of(b"certificate")));
    assert!(Signer::certificate(&mut Cursor::new(b"PK\x05\x06")).is_none());
    // Cut off, it is not an APK, and nothing panics.
    for end in 0..apk.len() - 2 {
        assert!(Signer::certificate(&mut Cursor::new(&apk[..end])).is_none());
    }
}

#[test]
fn the_time_zone_says_the_country() {
    let scratch = Scratch::new("test-zone").unwrap();
    let clock = scratch.path("localtime");
    let zones = "# comment\nCZ\t+5005+01426\tEurope/Prague\nSK\t+4809+01707\tEurope/Bratislava\n";
    let zones = scratch.write("zone.tab", zones.as_bytes()).unwrap();
    symlink("/etc/zoneinfo/Europe/Bratislava", &clock).unwrap();
    let country = || Locale::country_of(Path::new(&clock), Path::new(&zones));
    assert_eq!(country().as_deref(), Some("SK"));
    fs::remove_file(&clock).unwrap();
    symlink("/etc/zoneinfo/UTC", &clock).unwrap();
    assert_eq!(country(), None);
}
