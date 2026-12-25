//! AMD's voltage offsets: a CPU's Curve Optimizer and a GPU's overdrive.

use std::path::Path;
use std::process::Command;

use tracing::{info, warn};

use crate::state::Saved;
use crate::sysfs::{list, put, read};

/// The Curve Optimizer offset the `ryzenadj` argument takes: a negative
/// offset counts down from 0x100000.
#[must_use]
pub fn curve_argument(offset: i32) -> u32 {
    if offset < 0 {
        0x10_0000 - offset.unsigned_abs()
    } else {
        offset.unsigned_abs()
    }
}

pub(crate) fn undervolt_ryzen(ryzenadj: &Path, offset: i32) -> Vec<Saved> {
    // ryzenadj reaches the CPU's power management through the ryzen_smu
    // module, which a machine without that CPU never loads.
    let _ = Command::new("modprobe").arg("ryzen_smu").status();
    match Command::new(ryzenadj)
        .arg(format!("--set-coall={}", curve_argument(offset)))
        .output()
    {
        Ok(out) if out.status.success() => {
            info!("Curve Optimizer {offset}");
            vec![Saved::Ryzenadj(ryzenadj.to_owned())]
        }
        Ok(out) => {
            warn!(
                "ryzenadj: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            vec![]
        }
        Err(e) => {
            warn!("cannot run ryzenadj: {e}");
            vec![]
        }
    }
}

/// amdgpu's overdrive file, on a card whose generation takes a voltage
/// offset (RDNA 3 and newer list `OD_VDDGFX_OFFSET` in it). Overdrive is
/// off unless `amdgpu.ppfeaturemask` has bit 14 set, which the module
/// asks for when it enables this; without it the file is absent.
pub(crate) fn undervolt_amdgpu(root: &Path, mv: i32) -> Vec<Saved> {
    let mut done = vec![];
    for card in list(&root.join("sys/class/drm")) {
        let file = card.join("device/pp_od_clk_voltage");
        if !read(&file).is_some_and(|t| t.contains("OD_VDDGFX_OFFSET")) {
            continue;
        }
        let result = put(&file, &format!("vo {mv}")).and_then(|()| put(&file, "c"));
        match result {
            Ok(()) => {
                info!("{}: GPU voltage {mv} mV", card.display());
                done.push(Saved::Amdgpu(file));
            }
            Err(e) => warn!("{}: GPU voltage stays as it is: {e}", card.display()),
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_negative_curve_offset_counts_down_from_the_top() {
        assert_eq!(curve_argument(-10), 1_048_566);
        assert_eq!(curve_argument(0), 0);
        assert_eq!(curve_argument(5), 5);
    }
}
