use mcsapi_theme::{Density, Scheme};

use super::*;

fn theme(json: &str) -> Theme {
    Published::parse(json).unwrap().theme()
}

#[test]
fn a_computer_without_a_touchscreen_gets_compact_sizes() {
    let compact = theme(r#"{"id":"derisk-light","scheme":"light","density":"compact"}"#);
    assert_eq!(compact, Theme::light().compact());
    let roomy = theme(r#"{"id":"derisk-light","scheme":"light","density":"roomy"}"#);
    assert_eq!(roomy, Theme::light());
}

#[test]
fn an_older_derisk_names_no_density() {
    let theme = theme(r#"{"id":"derisk-dark","scheme":"dark"}"#);
    assert_eq!(theme.density, Density::Roomy);
}

#[test]
fn a_theme_without_its_file_stays_light_or_dark() {
    let light = theme(r#"{"id":"no-such-theme","scheme":"light"}"#);
    assert_eq!(light.scheme, Scheme::Light);
    let dark = theme(r#"{"id":"no-such-theme","scheme":"dark"}"#);
    assert_eq!(dark.scheme, Scheme::Dark);
}

#[test]
fn plugging_a_touchscreen_in_publishes_another_theme() {
    let parse = |density: &str| {
        Published::parse(&format!(r#"{{"id":"derisk-dark","density":"{density}"}}"#)).unwrap()
    };
    assert_ne!(parse("compact"), parse("roomy"));
    assert_eq!(Published::parse("{"), None);
}
