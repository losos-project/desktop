//! What the guest says of itself.

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};

use super::wide;

pub fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into())
}

/// "Windows 11 Pro 24H2" and the like, from the registry's own words.
pub fn system_version() -> String {
    let read = |name: &str| -> Option<String> {
        let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let value = wide(name);
        let mut buffer = vec![0u16; 256];
        let mut size = (buffer.len() * 2) as u32;
        unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(value.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr() as *mut _),
                Some(&mut size),
            )
            .ok()
            .ok()?;
        }
        let len = (size as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buffer[..len]))
    };
    // Windows 11 still says "Windows 10" in ProductName.
    let build: u32 = read("CurrentBuildNumber")
        .and_then(|b| b.parse().ok())
        .unwrap_or(0);
    let product = read("ProductName").unwrap_or_else(|| "Windows".into());
    let product = if build >= 22000 {
        product.replace("Windows 10", "Windows 11")
    } else {
        product
    };
    match read("DisplayVersion") {
        Some(v) => format!("{product} {v}"),
        None => product,
    }
}
