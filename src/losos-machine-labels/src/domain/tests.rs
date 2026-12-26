use super::*;

fn domain(metadata: &str, devices: &str) -> String {
    format!(
        "<domain type='kvm'><name>m</name><metadata>{metadata}</metadata><devices>{devices}</devices></domain>"
    )
}

const CARD: &str = "<interface type='network'><mac address='52:54:00:12:34:56'/><source network='default' bridge='virbr0'/><target dev='vnet3'/><model type='virtio'/></interface>";

#[test]
fn reads_the_label_and_the_ports() {
    let xml = domain(
        &format!(
            "<pm:machine xmlns:pm='{PM_NAMESPACE}'><pm:label>blue</pm:label><pm:template name='losos' digest='d'/></pm:machine>"
        ),
        &format!("{CARD}<interface type='network'><target dev='vnet4'/></interface>"),
    );
    assert_eq!(
        read(&xml).unwrap(),
        Machine {
            group: Group::Label("blue"),
            ports: vec!["vnet3".into(), "vnet4".into()],
            macs: vec![("52:54:00:12:34:56".into(), "vnet3".into())],
        }
    );
}

#[test]
fn red_is_untrusted_and_any_prefix_will_do() {
    let xml = domain(
        &format!("<x:machine xmlns:x='{PM_NAMESPACE}'><x:label> red </x:label></x:machine>"),
        CARD,
    );
    assert_eq!(read(&xml).unwrap().group, Group::Untrusted);
}

#[test]
fn the_boxes_machine_by_its_template() {
    let xml = domain(
        &format!(
            "<pm:machine xmlns:pm='{PM_NAMESPACE}'><pm:label>green</pm:label><pm:template name='losos-boxes' digest='d'/></pm:machine>"
        ),
        CARD,
    );
    assert_eq!(read(&xml).unwrap().group, Group::Boxes);
}

#[test]
fn no_label_and_unknown_labels() {
    assert_eq!(read(&domain("", CARD)).unwrap().group, Group::Unlabelled);
    // Another namespace's label is not pm's.
    let other = domain(
        "<o:machine xmlns:o='urn:other'><o:label>blue</o:label></o:machine>",
        CARD,
    );
    assert_eq!(read(&other).unwrap().group, Group::Unlabelled);
    let unknown = domain(
        &format!("<pm:machine xmlns:pm='{PM_NAMESPACE}'><pm:label>teal</pm:label></pm:machine>"),
        CARD,
    );
    assert_eq!(read(&unknown).unwrap().group, Group::Untrusted);
}

#[test]
fn ports_that_could_inject_are_left_out() {
    let xml = domain(
        "",
        "<interface type='network'><target dev='vnet0 } ; flush ruleset'/></interface><interface type='user'/>",
    );
    assert_eq!(read(&xml).unwrap().ports, [""; 0]);
    assert!(is_port("vnet12"));
    assert!(!is_port("a-very-long-name0"));
    assert!(!is_port("\"vnet\""));
}

#[test]
fn mac_addresses_are_checked_before_they_enter_nft() {
    assert!(is_mac("52:54:00:12:34:56"));
    assert!(!is_mac("52:54:00:12:34:zz"));
    assert!(!is_mac("52:54:00:12:34"));
}
