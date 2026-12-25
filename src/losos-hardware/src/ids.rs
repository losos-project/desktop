//! The device IDs a rule lists, in the forms the lists are written in.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::report::Device;

/// Device IDs a rule lists: bare device IDs, which belong to the rule's
/// vendor, and vendor:device pairs.
#[derive(Debug, Clone, Default)]
pub struct Ids {
    devices: BTreeSet<u16>,
    pairs: BTreeSet<(u16, u16)>,
}

impl Ids {
    pub(crate) fn contains(&self, vendor: Option<u16>, d: &Device) -> bool {
        self.pairs.contains(&(d.vendor, d.device))
            || (vendor == Some(d.vendor) && self.devices.contains(&d.device))
    }
}

impl<'de> Deserialize<'de> for Ids {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut ids = Ids::default();
        for value in Vec::<Value>::deserialize(d)? {
            match value.as_str().and_then(|s| s.split_once(':')) {
                Some((v, dev)) => {
                    let pair = (parse_id(&v.into()), parse_id(&dev.into()));
                    let (Ok(v), Ok(dev)) = pair else {
                        return Err(serde::de::Error::custom(format!(
                            "not a vendor:device pair: {value}"
                        )));
                    };
                    ids.pairs.insert((v, dev));
                }
                None => {
                    ids.devices
                        .insert(parse_id(&value).map_err(serde::de::Error::custom)?);
                }
            }
        }
        Ok(ids)
    }
}

/// An ID as a number, or as hex with or without "0x", which is how
/// NVIDIA's table and libfprint's list write them.
fn parse_id(value: &Value) -> Result<u16, String> {
    let parsed = match value {
        Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
        Value::String(s) => {
            let hex = s.trim_start_matches("0x").trim_start_matches("0X");
            u16::from_str_radix(hex, 16).ok()
        }
        _ => None,
    };
    parsed.ok_or_else(|| format!("not a 16-bit ID: {value}"))
}
