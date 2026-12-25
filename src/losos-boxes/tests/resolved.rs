//! resolved's replies, in the shapes that it sends them.

use std::net::IpAddr;

use losos_boxes::{
    browse_events, hostname_addresses, parse_resolved, txt_value, Instance, LososBox, Seen,
    BOX_TYPE,
};
use serde_json::json;

fn instance(name: &str, service_type: &str, family: i64) -> Instance {
    Instance {
        name: name.into(),
        service_type: service_type.into(),
        domain: "local".into(),
        ifindex: 2,
        family,
    }
}

fn mattbox(version: Option<&str>) -> LososBox {
    LososBox {
        host: "mattbox.local".into(),
        port: 80,
        version: version.map(str::to_owned),
    }
}

#[test]
fn reads_browse_events() {
    // The shape resolved's varlink-io.systemd.Resolve.c defines.
    let reply = json!({"browserServiceData": [
        {"updateFlag": "added", "family": 2, "name": "mattbox",
         "type": "_losos._tcp", "domain": "local", "ifindex": 2},
        {"updateFlag": "removed", "family": 10, "name": "old",
         "type": "_losos._tcp", "domain": "local", "ifindex": 3},
        {"updateFlag": "added", "family": 2, "name": null,
         "type": "_losos._tcp", "domain": "local", "ifindex": 2}
    ]});
    let events: Vec<Seen> = browse_events(&reply).collect();
    assert_eq!(
        events,
        [
            Seen::Added(instance("mattbox", BOX_TYPE, 2)),
            Seen::Removed(Instance {
                ifindex: 3,
                ..instance("old", BOX_TYPE, 10)
            }),
        ]
    );
    assert_eq!(browse_events(&json!({})).count(), 0);
}

#[test]
fn reads_a_resolved_service() {
    let reply = json!({
        "services": [{"priority": 0, "weight": 0, "port": 80,
            "hostname": "mattbox.local.",
            "addresses": [
                {"ifindex": 2, "family": 2, "address": [192, 168, 1, 23]},
                {"ifindex": 2, "family": 10,
                 "address": [254,128,0,0,0,0,0,0,0,0,0,0,0,0,0,1]}
            ]}],
        "txt": ["txtvers=1", "version=v0.4.0"],
        "canonical": {"name": "mattbox", "type": "_losos._tcp", "domain": "local"},
        "flags": 0
    });
    let resolved = parse_resolved(&reply).unwrap();
    assert_eq!(resolved.host, "mattbox.local");
    assert_eq!(resolved.port, 80);
    assert_eq!(
        resolved.addresses,
        [
            ("192.168.1.23".parse().unwrap(), 2),
            ("fe80::1".parse().unwrap(), 2)
        ]
    );
    assert_eq!(txt_value(&resolved.txt, "version"), Some("v0.4.0"));
    assert_eq!(
        LososBox::announced(&resolved),
        Some(mattbox(Some("v0.4.0")))
    );
    assert!(parse_resolved(&json!({"services": []})).is_none());
}

#[test]
fn reads_resolved_hostnames() {
    let reply = json!({ "addresses": [
        { "ifindex": 2, "family": 10, "address": [254, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1] },
        { "ifindex": 2, "family": 2, "address": [192, 168, 1, 20] },
    ], "name": "mattbox.local" });
    assert_eq!(
        hostname_addresses(&reply),
        [
            "192.168.1.20".parse::<IpAddr>().unwrap(),
            "fe80::1".parse().unwrap()
        ]
    );
    assert_eq!(hostname_addresses(&json!({})), Vec::<IpAddr>::new());
}
