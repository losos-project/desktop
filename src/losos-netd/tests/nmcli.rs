//! nmcli's language as derisk speaks it, read and printed.

use losos_netd::nmcli::*;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn reads_what_derisk_asks() {
    let c = parse(&args("-t -f STATE general")).unwrap();
    assert_eq!(c.request, Request::General);
    assert!(c.output.terse);
    assert_eq!(c.output.fields, Some(vec!["STATE".into()]));

    let c = parse(&args("-t -g STATE general")).unwrap();
    assert!(c.output.values_only);

    assert_eq!(
        parse(&args("-t -f DEVICE,TYPE,STATE device"))
            .unwrap()
            .request,
        Request::Devices
    );
    assert_eq!(
        parse(&args(
            "-t -f IN-USE,SSID-HEX,SIGNAL,SECURITY device wifi list ifname wlan0 --rescan no"
        ))
        .unwrap()
        .request,
        Request::WifiList {
            ifname: Some("wlan0".into()),
            rescan: false
        }
    );
    assert_eq!(
        parse(&args("-t device wifi rescan ifname wlan0"))
            .unwrap()
            .request,
        Request::WifiRescan {
            ifname: Some("wlan0".into())
        }
    );
    assert_eq!(
        parse(&args("-t -f UUID,TYPE,ACTIVE connection show"))
            .unwrap()
            .request,
        Request::Connections
    );
    assert_eq!(
        parse(&args("-t -g 802-11-wireless.ssid connection show uuid abc"))
            .unwrap()
            .request,
        Request::Connection {
            key: Key::Uuid("abc".into())
        }
    );
    let c = parse(&args(
        "--wait 30 connection up uuid abc passwd-file /dev/stdin",
    ))
    .unwrap();
    assert_eq!(c.wait, Some(30));
    assert_eq!(
        c.request,
        Request::Up {
            key: Key::Uuid("abc".into()),
            passwd_file: Some("/dev/stdin".into())
        }
    );
    assert_eq!(
        parse(&args("-t connection delete uuid abc"))
            .unwrap()
            .request,
        Request::Delete {
            key: Key::Uuid("abc".into())
        }
    );
    assert_eq!(parse(&args("monitor")).unwrap().request, Request::Monitor);
}

#[test]
fn reads_an_add() {
    let line: Vec<String> = [
        "-t",
        "connection",
        "add",
        "type",
        "wifi",
        "ifname",
        "wlan0",
        "con-name",
        "Home: 2",
        "ssid",
        "Home: 2",
        "save",
        "yes",
        "wifi-sec.key-mgmt",
        "sae",
        "wifi-sec.pmf",
        "required",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    assert_eq!(
        parse(&line).unwrap().request,
        Request::Add(Add {
            ifname: Some("wlan0".into()),
            name: Some("Home: 2".into()),
            ssid: "Home: 2".into(),
            save: true,
            key_mgmt: Some("sae".into()),
            pmf: Some("required".into()),
            psk: None,
        })
    );
    assert!(parse(&args("connection add type ethernet ifname eth0")).is_err());
}

#[test]
fn refuses_the_rest() {
    assert!(parse(&args("connection modify uuid abc ipv4.method manual")).is_err());
    assert!(parse(&args("networking off")).is_err());
}

#[test]
fn reads_a_passwd_file() {
    assert_eq!(
        passwd_file_psk("802-11-wireless-security.psk:a:b c\n").as_deref(),
        Some("a:b c")
    );
    assert_eq!(passwd_file_psk("nothing\n"), None);
}

#[test]
fn prints_like_nmcli() {
    let rows: Vec<Row> = vec![
        vec![
            ("DEVICE", "wlan0".into()),
            ("TYPE", "wifi".into()),
            ("STATE", "connected".into()),
            ("CONNECTION", "Home:2".into()),
        ],
        vec![
            ("DEVICE", "eth0".into()),
            ("TYPE", "ethernet".into()),
            ("STATE", "unavailable".into()),
            ("CONNECTION", String::new()),
        ],
    ];
    let terse = Output {
        terse: true,
        fields: Some(vec!["DEVICE".into(), "CONNECTION".into()]),
        values_only: false,
    };
    assert_eq!(
        format(&rows, &terse, &[]).unwrap(),
        "wlan0:Home\\:2\neth0:\n"
    );
    let table = Output {
        terse: false,
        fields: None,
        values_only: false,
    };
    assert_eq!(
        format(&rows, &table, &["DEVICE", "STATE"]).unwrap(),
        "DEVICE  STATE\nwlan0   connected\neth0    unavailable\n"
    );
    let bad = Output {
        terse: true,
        fields: Some(vec!["NOPE".into()]),
        values_only: false,
    };
    assert!(format(&rows, &bad, &[]).is_err());
    assert_eq!(hex(b"a\"b"), "612262");
}
