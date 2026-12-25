//! The card: listing the ones there are, recording which one goes, and
//! moving it to vfio-pci at boot.

use std::path::Path;

use losos_gaming::gpu;
use losos_gaming::reserve::Reservation;
use miette::{bail, IntoDiagnostic, WrapErr};

/// What `bind` moved this boot, one PCI function a line.
pub(super) const BOUND: &str = "/run/losos-gaming/functions";

/// `gpus`: every card and whether it can go.
pub(super) fn gpus(sys: &Path, keep: &[String], args: &[String]) -> miette::Result<()> {
    let gpus = gpu::gpus(sys, keep);
    if args.iter().any(|a| a == "--json") {
        let reserved = Reservation::read();
        let chosen = gpu::choose(&gpus).map(|g| g.function.address.clone());
        let json = serde_json::json!({
            "reserved": reserved,
            "suggested": chosen,
            "gpus": gpus.iter().map(|g| serde_json::json!({
                "address": g.function.address,
                "vendor": format!("{:04x}", g.function.vendor),
                "device": format!("{:04x}", g.function.device),
                "driver": g.function.driver,
                "boot_vga": g.boot_vga,
                "takes": g.takes.as_ref().ok().map(|t| t.iter().map(|f| &f.address).collect::<Vec<_>>()),
                "refused": g.takes.as_ref().err(),
            })).collect::<Vec<_>>(),
        });
        println!("{json:#}");
    } else {
        for g in &gpus {
            let f = &g.function;
            let note = match (&g.takes, g.boot_vga) {
                (Err(why), _) => format!("stays: {why}"),
                (Ok(_), true) => "the firmware's screen is on it".to_owned(),
                (Ok(t), false) => format!("can go, with {} function(s)", t.len()),
            };
            println!(
                "{} {:04x}:{:04x} {} — {note}",
                f.address,
                f.vendor,
                f.device,
                f.driver.as_deref().unwrap_or("no driver")
            );
        }
    }
    Ok(())
}

/// `reserve`: records the card that goes from the next boot on.
pub(super) fn reserve(sys: &Path, keep: &[String], args: &[String]) -> miette::Result<()> {
    let Some(address) = args.get(1) else {
        bail!("usage: losos-gaming reserve <address>|none");
    };
    Reservation::change(address, &gpu::gpus(sys, keep))
}

/// `bind`: moves the reserved card to vfio-pci.
pub(super) fn bind(sys: &Path, keep: &[String]) -> miette::Result<()> {
    let Some(address) = Reservation::read() else {
        return Ok(());
    };
    // Never fails the boot: the card stays on the host and the
    // machine cannot start, which `status` says.
    let takes = match gpu::takes(sys, &address, keep) {
        Ok(takes) => takes,
        Err(why) => {
            tracing::warn!(address, why, "the card stays on the host");
            return Ok(());
        }
    };
    gpu::bind(sys, &takes)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot move {address} to vfio-pci"))?;
    if let Some(dir) = Path::new(BOUND).parent() {
        std::fs::create_dir_all(dir).into_diagnostic()?;
    }
    let text: String = takes.iter().map(|f| format!("{}\n", f.address)).collect();
    std::fs::write(BOUND, text).into_diagnostic()
}
