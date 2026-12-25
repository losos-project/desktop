//! The `.desktop` files a box gets, on the network and away from it.

use losos_boxes::{LososBox, Opens};

fn mattbox(version: Option<&str>) -> LososBox {
    LososBox {
        host: "mattbox.local".into(),
        port: 80,
        version: version.map(str::to_owned),
    }
}

#[test]
fn writes_an_entry() {
    let entry = mattbox(Some("v0.4.0")).desktop_entry(Opens::AdminPages);
    assert!(entry.contains("\nName=mattbox\n"));
    assert!(entry.contains("\nComment=LosOS v0.4.0 box at mattbox.local\n"));
    assert!(entry.contains("\nExec=xdg-open http://mattbox.local/\n"));
    assert!(entry.contains("\n[Desktop Action terminal]\nName=Manage in the terminal\n"));
    assert!(entry.contains("losos-boxes terminal http://mattbox.local\n"));
    let entry = mattbox(None).desktop_entry(Opens::Terminal);
    assert!(entry.contains(
        "\nExec=derisk-terminal --app-id=org.losos.Boxes --title=mattbox \
         losos-boxes terminal http://mattbox.local\n"
    ));
    assert!(entry.contains("\n[Desktop Action pages]\nName=Open the admin pages\n"));
    assert!(entry.contains("\nExec=xdg-open http://mattbox.local/\n"));
    assert_eq!(mattbox(None).file_name(), "losos-box-mattbox.local.desktop");
    let other = LososBox::new("MattBox.local.", 8080, Some("v0.4.0 x")).unwrap();
    assert_eq!(other.host, "mattbox.local");
    assert_eq!(other.version, None);
    assert_eq!(other.url(), "http://mattbox.local:8080");
    // Whatever a stranger on the LAN answers mDNS with, nothing but a
    // host name reaches an Exec line.
    for host in [
        "box 1.local",
        "box;rm.local",
        "",
        "-x.local",
        "a..local",
        "x\n.local",
    ] {
        assert_eq!(LososBox::new(host, 80, None), None, "{host}");
    }
}

#[test]
fn a_box_away_opens_in_losos_and_its_cloud_through_the_edge() {
    let found = LososBox::at("http://mattbox.local").unwrap();
    assert_eq!(found, mattbox(None));
    assert_eq!(
        LososBox::at("http://mattbox.local:8080").unwrap().port,
        8080
    );
    assert!(LososBox::at("http://bad host").is_none());
    let entry = found.away_entry("http://mattbox.local", "https://mattbox.losos.cfd");
    assert!(entry.contains("Name=mattbox\n"), "{entry}");
    assert!(
        entry.contains("Exec=derisk-terminal --app-id=org.losos.Boxes --title=mattbox losos-boxes terminal http://mattbox.local\n"),
        "{entry}"
    );
    assert!(
        entry.contains(
            "Comment=LosOS box mattbox.local, away from home, through mattbox.losos.cfd\n"
        ),
        "{entry}"
    );
    assert!(!entry.contains("Actions="), "{entry}");
    let cloud = found.away_cloud_entry("https://mattbox.losos.cfd");
    assert!(cloud.contains("Name=LosOS Cloud — mattbox\n"), "{cloud}");
    assert!(
        cloud.contains("Exec=xdg-open https://mattbox.losos.cfd/cloud/\n"),
        "{cloud}"
    );
    assert_eq!(
        found.away_cloud_file_name(),
        "losos-box-mattbox.local@cloud.desktop"
    );
    // A box named like another's Cloud entry keeps its own launcher.
    let named_cloud = LososBox::at("http://mattbox.local-cloud").unwrap();
    assert_ne!(named_cloud.file_name(), found.away_cloud_file_name());
    assert!(LososBox::at("http://mattbox.local@cloud").is_none());
}
