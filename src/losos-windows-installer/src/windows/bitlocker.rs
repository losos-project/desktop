//! Whether `BitLocker` protects a drive, and suspending it while the boot
//! chain changes, through its WMI class.
use miette::{Result, bail};

use super::powershell::powershell;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BitLocker {
    Off,
    On,
    /// Encrypting or decrypting: the volume cannot be shrunk until it is
    /// done.
    Converting,
    /// The `BitLocker` WMI class is not there (an edition without it).
    Absent,
}

const BITLOCKER: &str = "Get-CimInstance -Namespace root/CIMV2/Security/MicrosoftVolumeEncryption \
     -ClassName Win32_EncryptableVolume";

#[must_use]
pub fn bitlocker(drive: &str) -> BitLocker {
    let Ok(v) = powershell(&format!(
        "{BITLOCKER} -Filter \"DriveLetter='{drive}'\" | \
         Select-Object ProtectionStatus, @{{n='Conversion';e={{($_ | Invoke-CimMethod -MethodName GetConversionStatus).ConversionStatus}}}}"
    )) else {
        return BitLocker::Absent;
    };
    // ConversionStatus: 0 fully decrypted, 1 fully encrypted, others moving.
    match (v["ProtectionStatus"].as_u64(), v["Conversion"].as_u64()) {
        (_, Some(c)) if c > 1 => BitLocker::Converting,
        (Some(1), _) => BitLocker::On,
        (Some(_), _) => BitLocker::Off,
        (None, _) => BitLocker::Absent,
    }
}

/// Suspends `BitLocker`'s TPM protector until Windows has started `reboots`
/// times.
///
/// # Errors
/// When `BitLocker` refuses, or `PowerShell` fails.
pub fn suspend_bitlocker(drive: &str, reboots: u32) -> Result<()> {
    // The firmware now starts Limine, which starts Windows' boot manager, so
    // the TPM measures a different chain than the one BitLocker sealed its key
    // to. While suspended the key is readable, and when the count runs out
    // BitLocker seals it again to the chain it then boots through. Without
    // this, the next Windows boot asks for the recovery key.
    let v = powershell(&format!(
        "{BITLOCKER} -Filter \"DriveLetter='{drive}'\" | \
         Invoke-CimMethod -MethodName DisableKeyProtectors -Arguments @{{DisableCount=[uint32]{reboots}}} | \
         Select-Object ReturnValue"
    ))?;
    match v["ReturnValue"].as_u64() {
        Some(0) => Ok(()),
        other => {
            bail!("BitLocker refused to suspend protection ({other:?})");
        }
    }
}
