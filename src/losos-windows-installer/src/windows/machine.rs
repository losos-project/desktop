//! What the running machine is: its firmware, processor, RAM and power
//! settings, and whether this program has administrator rights on it.
use std::io;

use miette::{IntoDiagnostic, Result, WrapErr, bail};
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, REG_DWORD, RRF_RT_REG_DWORD, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::SystemInformation::{
    FIRMWARE_TYPE, FirmwareTypeUefi, GetFirmwareType, GlobalMemoryStatusEx, IMAGE_FILE_MACHINE,
    IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, SHELLEXECUTEINFOW, ShellExecuteExW};

use super::bitlocker::{BitLocker, bitlocker};
use super::{last_error, size_of_u32, wide};

/// Asks for administrator rights by starting this program again through
/// UAC. False in the process that asked, which has nothing more to do.
///
/// # Errors
/// When they are not given.
pub fn ensure_admin() -> Result<bool> {
    // SAFETY: no arguments, no preconditions.
    if unsafe { IsUserAnAdmin() } != 0 {
        return Ok(true);
    }
    let exe = std::env::current_exe().into_diagnostic()?;
    let args: Vec<String> = std::env::args()
        .skip(1)
        .map(|a| format!("\"{}\"", a.replace('"', "\\\"")))
        .collect();
    let (verb, file, params) = (wide("runas"), wide(&exe), wide(args.join(" ")));
    // SAFETY: zeroed is this struct's documented default.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of_u32::<SHELLEXECUTEINFOW>();
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = 1; // SW_SHOWNORMAL
    // SAFETY: every pointer in info outlives the call.
    if unsafe { ShellExecuteExW(&raw mut info) } == 0 {
        bail!("LosOS's installer needs administrator rights, and they were not given");
    }
    Ok(false)
}

#[derive(Debug)]
pub struct Machine {
    pub uefi: bool,
    pub native: IMAGE_FILE_MACHINE,
    pub secure_boot: bool,
    pub ram: u64,
    pub fast_startup: bool,
    pub bitlocker: BitLocker,
}

impl Machine {
    #[must_use]
    pub fn arch(&self) -> Option<&'static str> {
        match self.native {
            IMAGE_FILE_MACHINE_AMD64 => Some("x86_64"),
            IMAGE_FILE_MACHINE_ARM64 => Some("aarch64"),
            _ => None,
        }
    }
}

const SECURE_BOOT_KEY: &str = r"SYSTEM\CurrentControlSet\Control\SecureBoot\State";
const POWER_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Power";

fn registry_dword(key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut size = size_of_u32::<u32>();
    // SAFETY: data and size are valid for the call.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut data).cast(),
            &raw mut size,
        )
    };
    (status == 0).then_some(data)
}

fn set_registry_dword(key: &str, value: &str, data: u32) -> Result<()> {
    let (key, value) = (wide(key), wide(value));
    // SAFETY: data lives across the call and the size matches.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            REG_DWORD,
            (&raw const data).cast(),
            size_of_u32::<u32>(),
        )
    };
    if status != 0 {
        bail!(
            "could not set {value:?}: {}",
            io::Error::from_raw_os_error(status.cast_signed())
        );
    }
    Ok(())
}

#[must_use]
pub fn system_drive() -> String {
    std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())
}

/// What this machine is.
///
/// # Errors
/// When the RAM size cannot be read.
pub fn machine() -> Result<Machine> {
    let mut firmware: FIRMWARE_TYPE = 0;
    // SAFETY: firmware is valid for the call.
    let uefi = unsafe { GetFirmwareType(&raw mut firmware) } != 0 && firmware == FirmwareTypeUefi;
    let (mut process, mut native) = (0, 0);
    // SAFETY: both outputs are valid for the call.
    if unsafe { IsWow64Process2(GetCurrentProcess(), &raw mut process, &raw mut native) } == 0 {
        native = IMAGE_FILE_MACHINE_AMD64;
    }
    // SAFETY: zeroed with dwLength set is how the call is made.
    let mut memory: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    memory.dwLength = size_of_u32::<MEMORYSTATUSEX>();
    // SAFETY: memory is valid for the call.
    if unsafe { GlobalMemoryStatusEx(&raw mut memory) } == 0 {
        return Err(last_error())
            .into_diagnostic()
            .wrap_err("reading the RAM size");
    }
    Ok(Machine {
        uefi,
        native,
        secure_boot: registry_dword(SECURE_BOOT_KEY, "UEFISecureBootEnabled") == Some(1),
        ram: memory.ullTotalPhys,
        // Fast startup is on unless HiberbootEnabled says 0.
        fast_startup: registry_dword(POWER_KEY, "HiberbootEnabled") != Some(0),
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
    set_registry_dword(POWER_KEY, "HiberbootEnabled", 0)
}
