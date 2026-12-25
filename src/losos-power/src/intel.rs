//! Intel CPUs' voltage planes, which an MSR sets.

use std::fs;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::process::Command;

use tracing::{info, warn};

use crate::state::Saved;

/// The MSR Intel's voltage planes are set through.
pub(crate) const VOLTAGE_MSR: u64 = 0x150;

/// A voltage plane of an Intel CPU, numbered as the MSR numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plane {
    Core = 0,
    Gpu = 1,
    Cache = 2,
    Uncore = 3,
    AnalogIo = 4,
}

impl Plane {
    #[must_use]
    pub fn parse(name: &str) -> Option<Plane> {
        Some(match name {
            "core" => Plane::Core,
            "gpu" => Plane::Gpu,
            "cache" => Plane::Cache,
            "uncore" => Plane::Uncore,
            "analogio" => Plane::AnalogIo,
            _ => return None,
        })
    }

    pub(crate) fn from_index(index: &str) -> Option<Plane> {
        [
            Plane::Core,
            Plane::Gpu,
            Plane::Cache,
            Plane::Uncore,
            Plane::AnalogIo,
        ]
        .into_iter()
        .find(|p| (*p as u8).to_string() == index)
    }
}

/// The MSR value that sets `plane`'s offset to `mv` millivolts. The
/// offset is an 11 bit two's complement number of 1/1.024 mV steps in
/// bits 21 to 31; the high half is the command, 0x80000011 for a write
/// with the plane in bits 8 to 11 of it.
#[must_use]
pub fn write_command(plane: Plane, mv: i32) -> u64 {
    // 1.024 is 128/125. Adding half of 125 before dividing rounds to the
    // nearest step, and no whole millivolt is halfway between two.
    let steps = (i64::from(mv) * 128 + 62).div_euclid(125);
    let offset = (steps.cast_unsigned() & 0x7ff) << 21;
    ((0x8000_0011u64 | ((plane as u64) << 8)) << 32) | offset
}

/// The MSR value that asks for `plane`'s offset to be read back.
#[must_use]
pub fn read_command(plane: Plane) -> u64 {
    (0x8000_0010u64 | ((plane as u64) << 8)) << 32
}

/// The millivolts the offset field of a read-back MSR value holds.
#[must_use]
pub fn offset_mv(msr: u64) -> i32 {
    // The field ends at the low half's sign bit, so shifting the half as a
    // signed number keeps the offset's sign.
    let [a, b, c, d, ..] = msr.to_le_bytes();
    let steps = i32::from_le_bytes([a, b, c, d]) >> 21;
    // Halves round away from zero.
    (steps * 125 + 64 * steps.signum()) / 128
}

/// Writes each plane's offset through the first CPU's MSR device and reads
/// it back. A CPU whose firmware locks the voltage interface either
/// refuses the write or keeps the old value; either is logged, and the
/// plane is not recorded, so `ac` has nothing to undo for it.
pub(crate) fn undervolt_intel(root: &Path, planes: &[(Plane, i32)]) -> Vec<Saved> {
    if planes.is_empty() {
        return vec![];
    }
    let device = root.join("dev/cpu/0/msr");
    if !device.exists() {
        // Under the root override there is no modprobe to run.
        if root == Path::new("/") {
            let _ = Command::new("modprobe").arg("msr").status();
        }
    }
    let Ok(msr) = fs::OpenOptions::new().read(true).write(true).open(&device) else {
        warn!("no MSR device: Intel undervolt skipped (kernel lockdown, or no msr module)");
        return vec![];
    };
    let mut done = vec![];
    for &(plane, mv) in planes {
        match set_plane(&msr, plane, mv) {
            Ok(()) => {
                info!("{plane:?} voltage {mv} mV");
                done.push(Saved::Plane(plane));
            }
            Err(e) => warn!("{plane:?} voltage stays as it is: {e}"),
        }
    }
    done
}

fn set_plane(msr: &fs::File, plane: Plane, mv: i32) -> io::Result<()> {
    msr.write_all_at(&write_command(plane, mv).to_le_bytes(), VOLTAGE_MSR)?;
    msr.write_all_at(&read_command(plane).to_le_bytes(), VOLTAGE_MSR)?;
    let mut back = [0u8; 8];
    msr.read_exact_at(&mut back, VOLTAGE_MSR)?;
    let got = offset_mv(u64::from_le_bytes(back));
    // The encoding rounds to 1/1.024 mV, so a millivolt either way is the
    // same request.
    if (got - mv).abs() > 1 {
        return Err(io::Error::other(format!(
            "asked for {mv} mV, the CPU reports {got} mV: its voltage interface is locked"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minus_fifty_millivolts_is_the_value_undervolt_tools_write() {
        // 0x80000011 for the core plane, offset f9a00000.
        assert_eq!(write_command(Plane::Core, -50), 0x8000_0011_f9a0_0000);
        // The cache is plane 2, the GPU plane 1.
        assert_eq!(write_command(Plane::Cache, -50), 0x8000_0211_f9a0_0000);
        assert_eq!(write_command(Plane::Gpu, 0), 0x8000_0111_0000_0000);
        assert_eq!(read_command(Plane::Core), 0x8000_0010_0000_0000);
    }

    #[test]
    fn an_offset_reads_back_as_the_millivolts_it_was_written_as() {
        for mv in [-100, -50, -30, -1, 0, 25] {
            let value = write_command(Plane::Core, mv) & 0xffff_ffff;
            assert!((offset_mv(value) - mv).abs() <= 1, "{mv}");
        }
    }

    #[test]
    fn every_offset_the_field_holds_reads_as_the_nearest_millivolt() {
        for steps in -1024..1024i32 {
            let field = u64::from(steps.cast_unsigned() & 0x7ff) << 21;
            let nearest = (f64::from(steps) / 1.024).round();
            // The command half and the bits under the field do not count.
            let msr = field | 0x8000_0011_001f_ffff;
            assert!((f64::from(offset_mv(msr)) - nearest).abs() < 0.5, "{steps}");
        }
    }

    #[test]
    fn an_offset_is_written_as_the_nearest_step() {
        // 25 mV is 25.6 steps, and -25 mV as many the other way.
        assert_eq!(write_command(Plane::Core, 25) & 0xffff_ffff, 26 << 21);
        assert_eq!(
            write_command(Plane::Core, -25) & 0xffff_ffff,
            (0x800 - 26) << 21
        );
    }
}
