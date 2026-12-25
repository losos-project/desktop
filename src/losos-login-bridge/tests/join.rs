//! The joined box: what is kept about it and read from its edge.

use losos_login_bridge::join::{
    dns_name, gateway_from_edge, is_local_gateway, realm, Gateway, Joined, Way, BOX_ADMINS,
};
use serde_json::json;

fn joined() -> Joined {
    Joined {
        host: "mattbox.local".into(),
        certificate: "-----BEGIN CERTIFICATE-----\nAAEC\nAw==\n-----END CERTIFICATE-----\n".into(),
        public_name: Some("mattbox.acme.losos.cfd".into()),
        gateway: Gateway {
            name: "office-1".into(),
            url: "http://gw.local:8443".into(),
            cluster: Some("office".into()),
        },
        realm: "office".into(),
        admin_groups: vec![BOX_ADMINS.into()],
        joined_by: "matus".into(),
        joined_at: 1,
    }
}

#[test]
fn tries_the_company_network_first() {
    let ways = joined().ways();
    assert_eq!(
        ways,
        [
            Way::Local {
                host: "mattbox.local".into(),
                certificate: vec![0, 1, 2, 3]
            },
            Way::Public {
                name: "mattbox.acme.losos.cfd".into()
            }
        ]
    );
    assert_eq!(ways[0].base(), "https://mattbox.local");
}

#[test]
fn keeps_what_it_wrote() {
    let path = std::env::temp_dir().join(format!("joined-{}.json", std::process::id()));
    assert_eq!(Joined::load(&path), Ok(None));
    joined().save(&path).unwrap();
    assert_eq!(Joined::load(&path), Ok(Some(joined())));
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn reads_the_boxs_gateway() {
    let edge = json!({"path": {"name": "office-1", "url": "http://gw.local:8443",
        "tunnel": "gw.local:7000", "source": "lan", "tier": "secondary",
        "cluster": "office", "member": "office-1"}});
    assert_eq!(gateway_from_edge(&edge), Some(joined().gateway));
    assert!(is_local_gateway(&edge));
    let official = json!({"path": {"name": "eu-1", "url": "https://register.losos.cfd",
        "tier": "tertiary"}});
    assert!(!is_local_gateway(&official));
    assert_eq!(gateway_from_edge(&json!({"path": null})), None);
}

#[test]
fn names_the_realm_after_the_cluster() {
    let mut gateway = joined().gateway;
    assert_eq!(realm(&gateway, "mattbox.local"), "office");
    gateway.cluster = None;
    assert_eq!(realm(&gateway, "mattbox.local"), "mattbox.local");
    gateway.cluster = Some("not a name".into());
    assert_eq!(realm(&gateway, "MattBox.local"), "mattbox.local");
    assert!(!dns_name("a..b"));
    assert!(!dns_name("-a"));
}

#[test]
fn makes_admins_of_the_named_groups() {
    assert!(joined().is_admin(&["losos-admins".into()]));
    assert!(!joined().is_admin(&["staff".into()]));
}
