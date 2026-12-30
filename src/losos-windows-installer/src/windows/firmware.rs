//! The firmware's variables, and the boot entries they hold.
use losos_windows_calls::Firmware;
use miette::{IntoDiagnostic, Result, WrapErr, bail};

use crate::efi;

pub(super) fn enable_firmware_access() -> Result<()> {
    if !Firmware::enable_access().into_diagnostic()? {
        bail!("Windows did not allow access to the firmware's boot entries");
    }
    Ok(())
}

pub(super) fn get_variable(name: &str) -> Result<Option<Vec<u8>>> {
    Firmware::variable(name, efi::GLOBAL_VARIABLE)
        .into_diagnostic()
        .wrap_err_with(|| format!("reading the firmware variable {name}"))
}

/// Sets `name`, or deletes it when `data` is empty.
pub(super) fn set_variable(name: &str, data: &[u8]) -> Result<()> {
    Firmware::set_variable(name, efi::GLOBAL_VARIABLE, efi::ATTRIBUTES, data)
        .into_diagnostic()
        .wrap_err_with(|| format!("writing the firmware variable {name}"))
}

/// A `Boot####` number and its load option.
pub(super) type BootEntry = (u16, Vec<u8>);

/// Every `Boot####` the firmware's order names, with its contents.
pub(super) fn boot_entries() -> Result<(Vec<u16>, Vec<BootEntry>)> {
    let order = efi::parse_order(&get_variable("BootOrder")?.unwrap_or_default());
    let mut entries = Vec::new();
    for &n in &order {
        if let Some(data) = get_variable(&efi::boot_variable(n))? {
            entries.push((n, data));
        }
    }
    Ok((order, entries))
}

pub(super) fn is_ours(option: &[u8], loader: &str) -> bool {
    efi::file_path(option).is_some_and(|p| p.eq_ignore_ascii_case(loader))
}
