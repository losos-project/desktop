//! What the running machine is: its firmware, processor, RAM and power
//! settings, and whether this program has administrator rights on it.
use losos_windows_calls::{Administrator, LocalMachine, Processor, System};
use miette::{IntoDiagnostic, Result, WrapErr, bail, miette};

use super::bitlocker::{BitLocker, bitlocker};

/// Asks for administrator rights by starting this program again through
/// UAC. False in the process that asked, which has nothing more to do.
///
/// # Errors
/// When they are not given.
pub fn ensure_admin() -> Result<bool> {
    if Administrator::is_current() {
        return Ok(true);
    }
    let exe = std::env::current_exe().into_diagnostic()?;
    let args: Vec<String> = std::env::args()
        .skip(1)
        .map(|a| format!("\"{}\"", a.replace('"', "\\\"")))
        .collect();
    if Administrator::start(&exe, &args.join(" ")).is_err() {
        bail!("LosOS's installer needs administrator rights, and they were not given");
    }
    Ok(false)
}

#[derive(Debug)]
pub struct Machine {
    pub uefi: bool,
    pub native: Processor,
    pub secure_boot: bool,
    pub ram: u64,
    pub fast_startup: bool,
    pub bitlocker: BitLocker,
}

impl Machine {
    #[must_use]
    pub fn arch(&self) -> Option<&'static str> {
        match self.native {
            Processor::X86_64 => Some("x86_64"),
            Processor::Aarch64 => Some("aarch64"),
            Processor::Other(_) => None,
        }
    }
}

const SECURE_BOOT_KEY: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";
const POWER_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Power";

#[must_use]
pub fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
}

/// What this machine is.
///
/// # Errors
/// When the RAM size cannot be read.
pub fn machine() -> Result<Machine> {
    let ram = System::memory()
        .into_diagnostic()
        .wrap_err("reading the RAM size")?;
    Ok(Machine {
        uefi: System::is_uefi(),
        // A Windows that does not say is one for x86_64.
        native: System::processor().unwrap_or(Processor::X86_64),
        secure_boot: LocalMachine::dword(SECURE_BOOT_KEY, "UEFISecureBootEnabled") == Some(1),
        ram,
        // Fast startup is on unless HiberbootEnabled says 0.
        fast_startup: LocalMachine::dword(POWER_KEY, "HiberbootEnabled") != Some(0),
        bitlocker: bitlocker(&system_drive()),
    })
}

/// Turns fast startup off. Hibernate itself stays as it was.
///
/// # Errors
/// When the registry does not take the setting.
pub fn disable_fast_startup() -> Result<()> {
    // With it on, "Shut down" hibernates the kernel with every disk's
    // partition table in memory, and LosOS's first boot adds partitions to
    // this one; a Windows that resumed from that would write back a table
    // that no longer exists.
    let value = "HiberbootEnabled";
    LocalMachine::set_dword(POWER_KEY, value, 0)
        .map_err(|error| miette!("could not set {value:?}: {error}"))
}
