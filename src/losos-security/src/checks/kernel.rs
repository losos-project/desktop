//! What the running kernel refuses, and to whom.

use super::{attr, Context};
use crate::attr::{Attr, AttrResult};

/// Kernel lockdown, which is what stops root from reading kernel memory.
///
/// The file reports every mode with the active one in brackets, e.g.
/// `none [integrity] confidentiality`, so the bracket is the reading.
pub(super) fn kernel_lockdown(ctx: &Context) -> Attr {
    let raw = ctx.read("/sys/kernel/security/lockdown");
    let active = raw.as_deref().and_then(|text| {
        text.split_whitespace()
            .find(|word| word.starts_with('['))
            .map(|word| word.trim_matches(['[', ']']).to_string())
    });

    let (result, success) = match active.as_deref() {
        Some("integrity") | Some("confidentiality") => (AttrResult::Locked, true),
        Some(_) => (AttrResult::NotLocked, false),
        None => (AttrResult::NotFound, false),
    };

    attr(
        "KernelLockdown",
        "Kernel lockdown",
        "Even an administrator cannot read or modify the running kernel's \
         memory, which is what keeps a compromised account from becoming a \
         compromised kernel.",
        result,
        3,
        success,
        match raw {
            Some(text) => format!("/sys/kernel/security/lockdown: {text}"),
            None => "/sys/kernel/security/lockdown: absent".to_string(),
        },
    )
}

/// Module signature enforcement: the kernel refuses unsigned modules.
pub(super) fn module_signing(ctx: &Context) -> Attr {
    let raw = ctx.read("/sys/module/module/parameters/sig_enforce");
    let enforced = raw.as_deref() == Some("Y");
    attr(
        "ModuleSigning",
        "Kernel module signatures",
        "The kernel loads only modules signed by a trusted key, so a driver \
         cannot be replaced without that key.",
        if enforced { AttrResult::Enabled } else { AttrResult::NotEnabled },
        3,
        enforced,
        format!(
            "/sys/module/module/parameters/sig_enforce: {}",
            raw.unwrap_or_else(|| "absent".to_string())
        ),
    )
}

/// An IOMMU, without which any DMA-capable device can read all of memory.
pub(super) fn iommu(ctx: &Context) -> Attr {
    // Collected: the evidence joins them and asks whether there are any.
    let groups: Vec<String> = ctx.entries("/sys/class/iommu").collect();
    let present = !groups.is_empty();
    attr(
        "Iommu",
        "Device memory protection",
        "Plugged-in devices are prevented from reading memory that does not \
         belong to them, which is the defence against a malicious peripheral.",
        if present { AttrResult::Enabled } else { AttrResult::NotEnabled },
        2,
        present,
        format!(
            "/sys/class/iommu: {}",
            if present { groups.join(", ") } else { "empty".to_string() }
        ),
    )
}

/// A sysctl that must be at or above a floor.
pub(super) fn sysctl_at_least(
    ctx: &Context,
    id: &str,
    summary: &str,
    description: &str,
    knob: &str,
    minimum: i64,
    hsi_level: u32,
) -> Attr {
    let path = format!("/proc/sys/{}", knob.replace('.', "/"));
    // The kernel shows some, such as BPF's, only to a capability this service
    // does without, so its unit leaves a copy (nixos/modules/services.nix).
    let raw = ctx
        .read(&path)
        .or_else(|| ctx.read(&format!("/run/losos-security/{knob}")));
    let value: Option<i64> = raw.as_deref().and_then(|t| t.parse().ok());
    let ok = value.map(|v| v >= minimum).unwrap_or(false);

    attr(
        id,
        summary,
        description,
        if ok { AttrResult::Enabled } else { AttrResult::NotEnabled },
        hsi_level,
        ok,
        match raw {
            Some(text) => format!("{path}: {text} (want >= {minimum})"),
            None if ctx.exists(&path) => format!("{path}: cannot be read"),
            None => format!("{path}: absent"),
        },
    )
}
