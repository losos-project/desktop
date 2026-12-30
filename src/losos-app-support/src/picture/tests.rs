//! Signs and other screens, drawn here.

use super::Picture;

/// A screen of 1920x1080 whose pixels `is_lit` by how far they are from the
/// middle, to the right and down.
fn screen(is_lit: impl Fn(f64, f64) -> bool) -> Vec<u8> {
    let mut file = b"P6\n1920 1080\n255\n".to_vec();
    for y in 0..1080 {
        for x in 0..1920 {
            let grey = u8::from(is_lit(f64::from(x - 960), f64::from(y - 540))) * 120;
            file.extend([grey; 3]);
        }
    }
    file
}

fn is_sign(is_lit: impl Fn(f64, f64) -> bool) -> bool {
    Picture::parse(&screen(is_lit)).unwrap().is_stop_sign()
}

fn ring(x: f64, y: f64, radius: f64) -> bool {
    (x.hypot(y) - radius).abs() < radius / 9.0
}

fn bar(x: f64, y: f64, radius: f64) -> bool {
    (x - y).abs() < radius / 6.0 && x.hypot(y) < radius
}

#[test]
fn knows_the_sign_with_its_address_below() {
    for radius in [36.0, 40.0, 60.0] {
        assert!(is_sign(|x, y| {
            let address = x.abs() < 120.0 && (270.0..280.0).contains(&y);
            ring(x, y, radius) || bar(x, y, radius) || address
        }));
    }
}

#[test]
fn takes_nothing_else_for_it() {
    assert!(!is_sign(|_, _| false), "a black screen");
    assert!(!is_sign(|_, _| true), "a white one");
    assert!(!is_sign(|x, y| x.hypot(y) < 40.0), "a logo");
    assert!(!is_sign(|x, y| ring(x, y, 40.0)), "a ring");
    let mirrored = |x: f64, y: f64| ring(x, y, 40.0) || bar(x, -y, 40.0);
    assert!(!is_sign(mirrored), "a bar the other way");
}

#[test]
fn reads_only_a_whole_file() {
    let file = screen(|_, _| false);
    assert!(Picture::parse(&file).is_some());
    assert!(Picture::parse(&file[..file.len() - 1]).is_none());
    assert!(Picture::parse(b"").is_none());
    assert!(Picture::parse(b"P6\nwide high\n255\n").is_none());
}
