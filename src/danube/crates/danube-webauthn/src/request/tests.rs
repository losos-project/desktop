use serde_json::json;

use super::options::{DEFAULT_TIMEOUT, MIN_TIMEOUT};
use super::*;

fn b(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

#[test]
fn client_data_is_serialised_in_order() {
    assert_eq!(
        client_data_json(Op::Get, &[1, 2, 3], "https://a.example"),
        r#"{"type":"webauthn.get","challenge":"AQID","origin":"https://a.example","crossOrigin":false}"#
    );
}

fn create(origin: &str, extra: Value) -> String {
    let mut options = json!({
        "rp": { "name": "Proton" },
        "user": { "id": b(b"user"), "name": "matus", "displayName": "Matus" },
        "challenge": b(&[7; 32]),
        "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }, { "type": "public-key", "alg": -257 }],
    });
    let Value::Object(extra) = extra else {
        panic!("extra options are an object");
    };
    options.as_object_mut().unwrap().extend(extra);
    json!({ "op": "create", "origin": origin, "publicKey": options }).to_string()
}

#[test]
fn a_registration_is_checked_against_the_tab() {
    let uri = "https://account.proton.me/u/0/mail/account-password";
    let request = parse(&create("https://account.proton.me", json!({})), uri).unwrap();
    assert_eq!(request.op, Op::Create);
    assert_eq!(request.rp_id, "account.proton.me");
    assert_eq!(request.timeout, DEFAULT_TIMEOUT);
    assert!(request
        .client_data_json
        .contains(r#""origin":"https://account.proton.me""#));

    let request = parse(
        &create(
            "https://account.proton.me",
            json!({ "rp": { "id": "proton.me" }, "timeout": 1 }),
        ),
        uri,
    )
    .unwrap();
    assert_eq!(request.rp_id, "proton.me");
    assert_eq!(request.timeout, MIN_TIMEOUT);

    // The page says it is another site, or names one.
    assert_eq!(
        parse(&create("https://evil.example", json!({})), uri)
            .unwrap_err()
            .name,
        "NotAllowedError"
    );
    assert_eq!(
        parse(
            &create(
                "https://account.proton.me",
                json!({ "rp": { "id": "google.com" } })
            ),
            uri
        )
        .unwrap_err()
        .name,
        "SecurityError"
    );
    // Plain http.
    assert_eq!(
        parse(
            &create("http://account.proton.me", json!({})),
            "http://account.proton.me/"
        )
        .unwrap_err()
        .name,
        "SecurityError"
    );
    // Only algorithms nobody supports.
    assert_eq!(
        parse(
            &create(
                "https://account.proton.me",
                json!({ "pubKeyCredParams": [{ "type": "public-key", "alg": 12345 }] })
            ),
            uri
        )
        .unwrap_err()
        .name,
        "NotSupportedError"
    );
}

#[test]
fn a_sign_in_takes_its_allow_list() {
    let message = json!({
        "op": "get",
        "origin": "https://account.proton.me",
        "publicKey": {
            "challenge": b(&[1; 32]),
            "rpId": "proton.me",
            "allowCredentials": [{ "type": "public-key", "id": b(&[9, 9]) }],
            "userVerification": "discouraged",
        },
    })
    .to_string();
    let request = parse(&message, "https://account.proton.me/login").unwrap();
    let Args::Get {
        allow,
        user_verification,
        app_id,
    } = &request.args
    else {
        panic!()
    };
    assert_eq!(allow, &[vec![9, 9]]);
    assert_eq!(*user_verification, UserVerificationRequirement::Discouraged);
    assert_eq!(app_id, &None);
    assert!(request
        .client_data_json
        .starts_with(r#"{"type":"webauthn.get""#));
}
