//! The space LosOS needs, and where its partitions land in it.
use super::*;
use crate::release::{File, Slot};

fn release() -> Release {
    let file = |n: &str| File {
        name: n.into(),
        sha256: "0".repeat(64),
    };
    Release {
        version: "20261007.102859".into(),
        uki: file("uki"),
        usr: Slot {
            file: file("usr"),
            uuid: Guid::parse_str("a28067f9-25ea-dd94-670f-df04370bfc83").unwrap(),
        },
        verity: Slot {
            file: file("verity"),
            uuid: Guid::parse_str("80afbdea-1680-4d3e-322a-5f743f301a68").unwrap(),
        },
    }
}

#[test]
fn adds_up_what_first_boot_will_make() {
    // 512M + 2 × (256M + 8G) + 8G + 4G + 16G of swap + slack.
    let need = required(8 * GIB, 16 * GIB);
    assert_eq!(
        need,
        512 * MIB + 2 * (256 * MIB + 8 * GIB) + 28 * GIB + 64 * MIB
    );
    assert_eq!(swap_size(4095), 4096);
}

#[test]
fn places_three_partitions_at_the_front_of_the_space() {
    let arch = Arch::named("x86_64").unwrap();
    let boot = Guid::new_v4();
    let region = Region {
        start: 20 * GIB + 123,
        end: 80 * GIB,
    };
    let p = plan(
        region,
        &release(),
        &arch,
        "losos-desktop",
        8 * GIB,
        8 * GIB,
        boot,
    )
    .unwrap();
    assert_eq!(p.boot.start, 20 * GIB + MIB);
    assert_eq!(p.verity.start, p.boot.end());
    assert_eq!(p.usr.start, p.verity.end());
    assert_eq!(p.usr.size, 8 * GIB);
    assert_eq!(p.usr.uuid, release().usr.uuid);
    assert_eq!(p.usr.label, "losos-desktop_20261007.102859");
    assert_eq!(p.verity.attributes, GPT_READ_ONLY);
    assert_eq!(
        p.boot.type_guid.to_string(),
        "bc13c2ff-59e6-4262-a352-b275fd6f7172"
    );
    assert_eq!(p.left, 80 * GIB - p.usr.end());
    assert!(p.left + p.usr.end() - p.boot.start >= required(8 * GIB, 8 * GIB));
}

#[test]
fn refuses_too_little_space() {
    let arch = Arch::named("x86_64").unwrap();
    let region = Region {
        start: 0,
        end: required(8 * GIB, 8 * GIB),
    };
    // Alignment from 0 costs nothing, so exactly enough fits...
    assert!(
        plan(
            region,
            &release(),
            &arch,
            "id",
            8 * GIB,
            8 * GIB,
            Guid::nil()
        )
        .is_ok()
    );
    // ...and a byte less does not.
    let short = Region {
        end: region.end - 1,
        ..region
    };
    assert!(
        plan(
            short,
            &release(),
            &arch,
            "id",
            8 * GIB,
            8 * GIB,
            Guid::nil()
        )
        .is_err()
    );
}

#[test]
fn sizes_read_to_a_tenth() {
    assert_eq!(size_text(0), "0.0 GB");
    assert_eq!(size_text(100 * MIB), "0.1 GB");
    assert_eq!(size_text(20 * GIB), "20.0 GB");
    assert_eq!(size_text(20 * GIB - 1), "20.0 GB");
    assert_eq!(size_text(31 * GIB + 600 * MIB), "31.6 GB");
    assert_eq!(size_text(u64::MAX), "17179869184.0 GB");
}
