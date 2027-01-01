use crate::{laptop::Laptop, searxng::Searxng};

struct Computer;

impl Computer {
    fn named(chassis: &str, maker: &str, model: &str) -> Option<Laptop> {
        let said = format!(
            r#"{{"Hostname":"mine","Chassis":"{chassis}","HardwareVendor":"{maker}",
                "HardwareModel":"{model}","HardwareSerial":null}}"#
        );
        Laptop::read(said.as_bytes()).unwrap()
    }
}

#[test]
fn only_a_laptop_that_says_its_model_is_looked_up() {
    assert!(Computer::named("laptop", "Dell Inc.", "XPS 13 9310").is_some());
    assert!(Computer::named("convertible", "HUAWEI", "MACH-WX9").is_some());
    for chassis in ["desktop", "vm", "tablet", "server"] {
        assert!(Computer::named(chassis, "Dell Inc.", "XPS 13 9310").is_none());
    }
    assert!(Computer::named("laptop", "Dell Inc.", "").is_none());
    assert!(Laptop::read(b"{}").unwrap().is_none());
}

#[test]
fn the_maker_is_named_once() {
    let name = |maker, model| Computer::named("laptop", maker, model).unwrap().to_string();
    assert_eq!(name("HUAWEI", "MACH-WX9"), "HUAWEI MACH-WX9");
    assert_eq!(name("HP", "HP Spectre x360"), "HP Spectre x360");
}

#[test]
fn the_search_is_a_valid_address() {
    assert_eq!(Searxng::escaped("XPS 13 & é"), "XPS%2013%20%26%20%C3%A9");
}
