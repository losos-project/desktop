//! Which drivers and services this machine gets, decided from
//! nixos-facter's report.
//!
//! The image is one build for every PC, so it carries drivers and services a
//! given machine has no use for. For most drivers that costs nothing: the
//! kernel names a module for each device it finds, and udev loads it. What
//! udev cannot do is choose. NVIDIA's open kernel module and nouveau both
//! claim every NVIDIA display controller, and which of them should drive a
//! card depends on which card it is; and a service such as fprintd or
//! thermald is only worth starting on a machine with a fingerprint reader or
//! an Intel CPU. NixOS's own answer, `hardware.facter`, reads the report
//! while the configuration is evaluated, which would mean a build per
//! machine; this reads the same report on the machine itself, at every boot,
//! and turns it into the files kmod and systemd already read from /run:
//!
//! - `modprobe.d/losos-hardware.conf` blacklists the drivers a matched rule
//!   displaces, and those a rule that did not match reserves for itself, so
//!   udev's coldplug loads neither;
//! - `modules-load.d/losos-hardware.conf` names the drivers matched rules
//!   want, which systemd-modules-load loads;
//! - `losos/hardware/flags/<flag>` exists for each flag a rule sets, which
//!   units that only make sense on that hardware test with
//!   `ConditionPathExists`;
//! - `losos/hardware/plan.json` records what matched and why, which is also
//!   what `losos-hardware fallback` reads after the modules were loaded.
//!
//! The rules come from the NixOS configuration (nixos/modules/hardware.nix),
//! so the image's modules decide what hardware means, and this program only
//! matches.

mod ids;
mod plan;
mod report;
mod rule;

pub use ids::Ids;
pub use plan::{Matched, Plan};
pub use report::{devices, Device};
pub use rule::{read_rules, Rule};
