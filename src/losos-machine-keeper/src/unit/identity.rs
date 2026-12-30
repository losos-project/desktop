//! What the computer's own firmware says of it, for a machine that passes for
//! it.

use std::{fmt::Write, fs, path::Path};

use crate::unit::Unit;

impl Unit {
    /// What the computer's own firmware says of it, as QEMU takes it.
    pub(crate) fn identity() -> Vec<String> {
        let described = |kind: u8, fields: &[(&str, &str)]| {
            fields
                .iter()
                .fold(format!("type={kind}"), |mut all, (key, file)| {
                    let text = fs::read_to_string(Path::new("/sys/class/dmi/id").join(file));
                    let text = text.unwrap_or_default();
                    let text = text.trim();
                    if !text.is_empty() && !text.contains(char::is_control) {
                        let _ = write!(all, ",{key}={}", text.replace(',', ",,"));
                    }
                    all
                })
        };
        vec![
            described(
                0,
                &[
                    ("vendor", "bios_vendor"),
                    ("version", "bios_version"),
                    ("date", "bios_date"),
                ],
            ),
            described(
                1,
                &[
                    ("manufacturer", "sys_vendor"),
                    ("product", "product_name"),
                    ("version", "product_version"),
                    ("serial", "product_serial"),
                    ("sku", "product_sku"),
                    ("family", "product_family"),
                ],
            ),
            described(
                2,
                &[
                    ("manufacturer", "board_vendor"),
                    ("product", "board_name"),
                    ("version", "board_version"),
                    ("serial", "board_serial"),
                    ("asset", "board_asset_tag"),
                ],
            ),
            described(
                3,
                &[
                    ("manufacturer", "chassis_vendor"),
                    ("version", "chassis_version"),
                    ("serial", "chassis_serial"),
                    ("asset", "chassis_asset_tag"),
                ],
            ),
        ]
    }
}
