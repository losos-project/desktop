use super::*;

#[test]
fn busids() {
    assert!(is_busid("1-2"));
    assert!(is_busid("3-1.4.2"));
    assert!(!is_busid("usb1"));
    assert!(!is_busid("1-2:1.0"));
    assert!(!is_busid("1-"));
}

#[test]
fn the_controller_is_the_function_before_the_root_hub() {
    let p = Path::new("/sys/devices/pci0000:00/0000:00:1c.0/0000:03:00.0/usb3/3-1/3-1.2");
    assert_eq!(controller_of(p).as_deref(), Some("0000:03:00.0"));
    assert_eq!(
        pci_functions(p).collect::<Vec<_>>(),
        ["0000:00:1c.0", "0000:03:00.0"]
    );
}

#[test]
fn modalias_matches_the_kernels() {
    let d = Device {
        vendor: 0x0781,
        product: 0x5581,
        release: 0x0100,
        interfaces: vec![Interface {
            number: 0,
            class: 8,
            subclass: 6,
            protocol: 0x50,
        }],
        ..Default::default()
    };
    assert_eq!(
        d.modaliases().collect::<Vec<_>>(),
        ["usb:v0781p5581d0100dc00dsc00dp00ic08isc06ip50in00"]
    );
}
