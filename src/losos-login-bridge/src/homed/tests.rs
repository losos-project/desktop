//! What the bridge reads from homed's records and asks homectl for.

use super::*;
use crate::join::{Gateway, BOX_ADMINS};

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
        joined_by: "matus".into(),
        joined_at: 1,
    }
}

fn ada(groups: &[&str]) -> Person {
    Person {
        name: "ada".into(),
        display_name: "Ada Lovelace".into(),
        email: Some("ada@example.com".into()),
        groups: groups.iter().map(|g| (*g).into()).collect(),
    }
}

#[test]
fn knows_when_homectl_is_about_to_ask() {
    assert!(asks_again(
        "Password incorrect or not sufficient, please try again."
    ));
    assert!(asks_again(
        "Security token not inserted, please enter password."
    ));
}

#[test]
fn reads_userdbs_records() {
    let home = "\u{1e}{\"userName\":\"ada\",\"realm\":\"office\",\"realName\":\"Ada\",\
        \"memberOf\":[\"wheel\",\"networkmanager\"],\"service\":\"io.systemd.Home\"}";
    assert_eq!(
        Record::parse(home),
        Some(Record {
            realm: Some("office".into()),
            real_name: Some("Ada".into()),
            email: None,
            member_of: vec!["wheel".into(), "networkmanager".into()],
            locked: false,
        })
    );
    assert_eq!(Record::parse(""), None);
}

#[test]
fn tells_company_accounts_from_local_ones() {
    let mut record = Record::parse("{\"userName\":\"ada\",\"realm\":\"office\"}").expect("a home");
    assert!(record.is_company(&joined()));
    record.realm = None;
    assert!(!record.is_company(&joined()));
}

#[test]
fn creates_an_administrator_with_the_device_groups() {
    assert_eq!(
        create_args(&ada(&[BOX_ADMINS]), &joined(), &["networkmanager".into()]),
        [
            "create",
            "ada",
            "--realm=office",
            "--real-name=Ada Lovelace",
            "--enforce-password-policy=no",
            "--member-of=wheel,networkmanager",
            "--email-address=ada@example.com",
        ]
    );
    let mut plain = ada(&["staff"]);
    plain.email = None;
    assert_eq!(
        create_args(&plain, &joined(), &[]),
        [
            "create",
            "ada",
            "--realm=office",
            "--real-name=Ada Lovelace",
            "--enforce-password-policy=no",
        ]
    );
}

#[test]
fn updates_only_what_changed_and_keeps_other_groups() {
    let record = Record {
        realm: Some("office".into()),
        real_name: Some("Ada Lovelace".into()),
        email: Some("ada@example.com".into()),
        member_of: vec!["networkmanager".into(), "wheel".into()],
        locked: false,
    };
    assert_eq!(
        update_args(&record, &ada(&[BOX_ADMINS]), &joined()),
        [""; 0]
    );
    assert_eq!(
        update_args(&record, &ada(&["staff"]), &joined()),
        ["update", "ada", "--offline", "--member-of=networkmanager"]
    );
    let renamed = Record {
        real_name: Some("Ada".into()),
        member_of: vec!["libvirtd".into()],
        locked: true,
        ..record
    };
    assert_eq!(
        update_args(&renamed, &ada(&[BOX_ADMINS]), &joined()),
        [
            "update",
            "ada",
            "--offline",
            "--real-name=Ada Lovelace",
            "--member-of=wheel,libvirtd",
            "--locked=no",
        ]
    );
}

#[test]
fn finds_the_device_groups_the_system_has() {
    assert_eq!(
        device_groups("wheel:x:1:\nnetworkmanager:x:57:\n"),
        ["networkmanager"]
    );
    assert_eq!(device_groups("wheel:x:1:\n"), [""; 0]);
}
