//! What a sync changes, given the box's people list and homed's accounts.

use losos_login_bridge::{
    homed::Record,
    join::{Gateway, Joined, BOX_ADMINS},
    sync::{parse_homes, parse_people, plan, Change, Listed},
};

fn joined() -> Joined {
    Joined {
        host: "mattbox.local".into(),
        certificate: String::new(),
        public_name: None,
        gateway: Gateway {
            name: "office-1".into(),
            url: "http://gw.local:8443".into(),
            cluster: Some("office".into()),
        },
        realm: "office".into(),
        admin_groups: vec![BOX_ADMINS.into()],
        joined_by: "ada".into(),
        joined_at: 0,
    }
}

fn home(realm: &str, groups: &[&str], locked: bool) -> Record {
    Record {
        realm: Some(realm.into()),
        real_name: None,
        email: None,
        member_of: groups.iter().map(|g| (*g).to_owned()).collect(),
        locked,
    }
}

fn listed(name: &str, groups: &[&str], disabled: bool) -> Listed {
    Listed {
        name: name.into(),
        groups: groups.iter().map(|g| (*g).to_owned()).collect(),
        disabled,
    }
}

#[test]
fn locks_people_the_box_removed_or_disabled() {
    let homes = vec![
        ("ada".into(), home("office", &["wheel"], false)),
        ("bob".into(), home("office", &[], false)),
        ("carol".into(), home("office", &[], false)),
    ];
    let people = vec![
        listed("ada", &[BOX_ADMINS], false),
        listed("bob", &["staff"], true),
    ];
    assert_eq!(
        plan(&joined(), &people, &homes),
        vec![Change::Lock("bob".into()), Change::Lock("carol".into())]
    );
}

#[test]
fn takes_wheel_from_someone_no_longer_an_administrator() {
    let homes = vec![(
        "ada".into(),
        home("office", &["wheel", "networkmanager"], false),
    )];
    let people = vec![listed("ada", &["staff"], false)];
    assert_eq!(
        plan(&joined(), &people, &homes),
        vec![Change::DropAdmin(
            "ada".into(),
            vec!["networkmanager".into()]
        )]
    );
}

#[test]
fn leaves_local_and_already_locked_accounts_alone() {
    let homes = vec![
        ("me".into(), home("elsewhere", &["wheel"], false)),
        ("dan".into(), home("office", &[], true)),
    ];
    assert!(plan(&joined(), &[], &homes).is_empty());
}

#[test]
fn reads_the_box_and_userdb() {
    let answer = serde_json::json!({ "people": [
        { "name": "ada", "displayName": "Ada", "email": "", "groups": ["losos-admins"], "disabled": false }
    ]});
    assert_eq!(
        parse_people(&answer),
        Some(vec![listed("ada", &[BOX_ADMINS], false)])
    );
    let listing = concat!(
        r#"{"userName":"ada","service":"io.systemd.Home","realm":"office","memberOf":["wheel"]}"#,
        "\n",
        r#"{"userName":"bob","service":"io.systemd.Home","realm":"office"}"#,
        "\n"
    );
    let homes = parse_homes(listing);
    assert_eq!(homes.len(), 2);
    assert_eq!(homes[0].0, "ada");
    assert_eq!(homes[0].1.realm.as_deref(), Some("office"));
}
