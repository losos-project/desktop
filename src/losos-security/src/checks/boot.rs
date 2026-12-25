//! The boot chain: the TPM, what it measured, and Secure Boot.

use std::fs;

use super::{attr, Context};
use crate::attr::{Attr, AttrResult};

/// A TPM 2.0 has to exist before anything can be sealed to it.
///
/// 1.2 is deliberately reported as not-supported rather than as a pass: it
/// cannot do the PCR policies systemd-cryptenroll binds a key with, so
/// treating it as "a TPM is present" would be reassuring and wrong.
pub(super) fn tpm_present(ctx: &Context) -> Attr {
    let version = ctx.read("/sys/class/tpm/tpm0/tpm_version_major");
    let (result, success, evidence) = match version.as_deref() {
        Some("2") => (
            AttrResult::Found,
            true,
            "/sys/class/tpm/tpm0/tpm_version_major: 2".to_string(),
        ),
        Some(other) => (
            AttrResult::NotSupported,
            false,
            format!("/sys/class/tpm/tpm0/tpm_version_major: {other} (2.0 required)"),
        ),
        None => (
            AttrResult::NotFound,
            false,
            "/sys/class/tpm/tpm0: absent".to_string(),
        ),
    };
    attr(
        "Tpm20",
        "TPM 2.0 device",
        "A TPM 2.0 lets the system seal disk encryption keys to the exact \
         software that booted, so a disk removed from this machine cannot be \
         unlocked elsewhere.",
        result,
        1,
        success,
        evidence,
    )
}

/// Measured boot: the firmware and boot chain recorded themselves into PCRs.
///
/// The event log's existence is the signal. Without it the PCR values exist but
/// nothing can say what produced them, which makes a policy bound to them
/// unauditable.
pub(super) fn measured_boot(ctx: &Context) -> Attr {
    let log = "/sys/kernel/security/tpm0/binary_bios_measurements";
    let present = ctx.exists(log);
    attr(
        "MeasuredBoot",
        "Measured boot",
        "Each stage of the boot recorded a measurement of the next into the \
         TPM. This is what makes it possible to tell whether the system that \
         booted is the system that was expected.",
        if present { AttrResult::Enabled } else { AttrResult::NotEnabled },
        2,
        present,
        format!("{log}: {}", if present { "present" } else { "absent" }),
    )
}

/// UEFI Secure Boot, read from the efivar rather than from a bootloader claim.
///
/// The variable's first four bytes are EFI attributes; the fifth is the value.
/// Reading it as text and looking for a `1` would be wrong -- it is binary, and
/// on a machine with Secure Boot off the byte is 0x00, which is not the
/// character '0'.
pub(super) fn secure_boot(ctx: &Context) -> Attr {
    const VAR: &str =
        "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
    let raw = fs::read(ctx.path(VAR)).ok();
    let (result, success, evidence) = match raw.as_deref() {
        Some(bytes) if bytes.len() >= 5 && bytes[4] == 1 => (
            AttrResult::Enabled,
            true,
            format!("{VAR}: byte 4 = 1"),
        ),
        Some(bytes) if bytes.len() >= 5 => (
            AttrResult::NotEnabled,
            false,
            format!("{VAR}: byte 4 = {}", bytes[4]),
        ),
        Some(_) => (
            AttrResult::Unknown,
            false,
            format!("{VAR}: shorter than 5 bytes"),
        ),
        None => (
            AttrResult::NotFound,
            false,
            format!("{VAR}: absent (not booted via UEFI?)"),
        ),
    };
    attr(
        "SecureBoot",
        "Secure Boot",
        "The firmware refused to run any boot code that was not signed by a \
         key it trusts.",
        result,
        1,
        success,
        evidence,
    )
}
