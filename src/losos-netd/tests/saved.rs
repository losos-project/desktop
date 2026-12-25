//! Saved networks, kept, imported and handed to `wpa_supplicant`.

use losos_netd::saved::*;

fn home() -> Saved {
    Saved {
        uuid: "4b1f".into(),
        name: "Home".into(),
        ssid: b"Home \"5G\"".to_vec(),
        key_mgmt: "wpa-psk".into(),
        pmf: String::new(),
        psk: "correct horse".into(),
    }
}

#[test]
fn round_trips() {
    assert_eq!(Saved::from_text(&home().to_text()), Some(home()));
}

#[test]
fn stores_and_removes() {
    let dir = std::env::temp_dir().join(format!("losos-netd-saved-{}", std::process::id()));
    store(&dir, &home()).unwrap();
    assert_eq!(load(&dir), [home()]);
    remove(&dir, "4b1f").unwrap();
    assert!(load(&dir).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reads_networkmanagers_keyfiles() {
    let keyfile = "[connection]\nid=Cafe\nuuid=9c2d\ntype=wifi\ninterface-name=wlp2s0\n\n\
                   [wifi]\nmode=infrastructure\nssid=Cafe\n\n\
                   [wifi-security]\nkey-mgmt=sae\npmf=3\npsk=latte art\n";
    assert_eq!(
        Saved::from_keyfile(keyfile),
        Some(Saved {
            uuid: "9c2d".into(),
            name: "Cafe".into(),
            ssid: b"Cafe".to_vec(),
            key_mgmt: "sae".into(),
            pmf: "required".into(),
            psk: "latte art".into(),
        })
    );
    let bytes = "[connection]\nid=x\nuuid=1\ntype=wifi\n[wifi]\nssid=104;105;\n";
    assert_eq!(Saved::from_keyfile(bytes).unwrap().ssid, b"hi");
    assert_eq!(
        Saved::from_keyfile("[connection]\nuuid=1\ntype=ethernet\n"),
        None
    );
    let eap = "[connection]\nid=x\nuuid=1\ntype=wifi\n[wifi]\nssid=Work\n[wifi-security]\nkey-mgmt=wpa-eap\n";
    assert_eq!(Saved::from_keyfile(eap), None);
}

#[test]
fn tells_wpa_supplicant() {
    let settings = home().wpa_settings();
    assert_eq!(settings[0], ("ssid", "486f6d652022354722".into()));
    assert_eq!(settings[1], ("key_mgmt", "WPA-PSK WPA-PSK-SHA256".into()));
    assert_eq!(settings[2], ("psk", "\"correct horse\"".into()));
    let quoted = Saved {
        psk: "a\"b".into(),
        key_mgmt: "sae".into(),
        ..home()
    };
    assert_eq!(
        quoted.wpa_settings()[2],
        ("sae_password", "\"a\"b\"".into())
    );
}
