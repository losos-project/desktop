//! The checks.
//!
//! fwupd's Host Security ID answers "is this machine's *firmware* trustworthy".
//! That is a real question and not the one a desktop user is asking, which is
//! closer to "is this machine set up the way a careful person would set it up".
//! lynis answers that for servers, in a shell script, with a report nobody
//! reads twice.
//!
//! So these are the OS-level half: TPM, disk encryption, kernel hardening,
//! boot integrity and unit sandboxing. They are emitted in fwupd's attribute
//! shape (see `attr.rs`) so GNOME renders them in the same list as the firmware
//! ones, which is the point -- a security report split across two applications
//! is two reports.
//!
//! # Every check names where it looked
//!
//! A check that reports a verdict without its evidence cannot be argued with,
//! and a security report nobody can argue with is a security report nobody can
//! correct. Each `Attr` carries the path it read and what it found, and the
//! panel shows it in the expanded row.
//!
//! # Every check is rooted
//!
//! Nothing here opens an absolute path directly: they all go through
//! [`Context::path`], which prefixes a configurable root. That is what makes
//! the suite testable -- `tests/` builds a directory of fixture sysfs files and
//! asserts the verdicts -- and it costs one function call.

use crate::attr::{Attr, AttrResult};
pub use crate::context::Context;

mod boot;
mod disks;
mod kernel;

use boot::{measured_boot, secure_boot, tpm_present};
use disks::{disk_encryption, verity_usr};
use kernel::{iommu, kernel_lockdown, module_signing, sysctl_at_least};

/// Build one attribute. Kept as a function rather than a constructor so each
/// check reads as a sentence.
#[allow(clippy::too_many_arguments)]
fn attr(
    id: &str,
    summary: &str,
    description: &str,
    result: AttrResult,
    hsi_level: u32,
    success: bool,
    evidence: String,
) -> Attr {
    Attr {
        appstream_id: format!("io.losos.SecurityAttr.{id}"),
        summary: summary.to_string(),
        description: description.to_string(),
        result,
        hsi_level,
        success,
        evidence,
    }
}

/// Run every check. Order is the order they are shown.
pub fn run(ctx: &Context) -> Vec<Attr> {
    vec![
        secure_boot(ctx),
        tpm_present(ctx),
        measured_boot(ctx),
        disk_encryption(ctx),
        verity_usr(ctx),
        kernel_lockdown(ctx),
        module_signing(ctx),
        iommu(ctx),
        sysctl_at_least(
            ctx,
            "KptrRestrict",
            "Kernel address exposure",
            "Kernel memory addresses are hidden from unprivileged programs, \
             which removes the easiest way to defeat address randomisation.",
            "kernel.kptr_restrict",
            1,
            2,
        ),
        sysctl_at_least(
            ctx,
            "DmesgRestrict",
            "Kernel log access",
            "The kernel log is readable only by administrators. It routinely \
             contains memory addresses and hardware details.",
            "kernel.dmesg_restrict",
            1,
            2,
        ),
        sysctl_at_least(
            ctx,
            "UnprivilegedBpf",
            "Unprivileged BPF",
            "Ordinary users cannot load BPF programs into the kernel. BPF is \
             powerful by design and has been a recurring source of privilege \
             escalation.",
            "kernel.unprivileged_bpf_disabled",
            1,
            3,
        ),
        sysctl_at_least(
            ctx,
            "BpfJitHarden",
            "BPF JIT hardening",
            "Kernel-generated machine code is hardened against being used as \
             an attack primitive.",
            "net.core.bpf_jit_harden",
            1,
            3,
        ),
    ]
}

/// The overall level, in fwupd's terms: the highest level at which every check
/// passed.
///
/// Deliberately the *weakest link* rather than a score or a percentage. A
/// machine with nine passes and one failure at level 1 is a machine with a
/// level 0 problem, and averaging that away is how a report becomes decoration.
pub fn overall_level(attrs: &[Attr]) -> u32 {
    let mut level = 0;
    for candidate in 1..=4 {
        let mut at_this_level = attrs.iter().filter(|a| a.hsi_level == candidate).peekable();

        // A level with no checks does NOT count as passed. `all()` on an empty
        // iterator is true, so without this a machine would be reported at the
        // highest level in the scale simply because nothing tests it -- the
        // most flattering possible answer, arrived at by testing nothing.
        if at_this_level.peek().is_none() {
            break;
        }

        if at_this_level.all(|a| a.success) {
            level = candidate;
        } else {
            break;
        }
    }
    level
}
