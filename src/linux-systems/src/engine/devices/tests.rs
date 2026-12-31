use super::Devices;

#[test]
fn a_machine_has_half_of_the_pc_within_limits() {
    let memory =
        |kilobytes: u64| Devices::memory(&format!("MemTotal: {kilobytes} kB\nMemFree: 1 kB"));
    assert_eq!(memory(2 << 20), 2048);
    assert_eq!(memory(12 << 20), 6144);
    assert_eq!(memory(64 << 20), 8192);
    assert_eq!(Devices::memory(""), 2048);
    assert_eq!([1, 6, 16, 64].map(Devices::processors), [2, 3, 8, 8]);
}

#[test]
fn the_time_zone_is_what_the_link_names() {
    let zone = Devices::zone("/etc/zoneinfo/Europe/Bratislava");
    assert_eq!(zone, Some("Europe/Bratislava"));
    assert_eq!(Devices::zone("/etc/zoneinfo/a,file=/etc/passwd"), None);
    assert_eq!(Devices::zone("elsewhere"), None);
}
