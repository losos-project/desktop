//! Which app a window or a process belongs to, and starting one.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::{sanitize, string, table, wide};

/// Starts an app as the Start menu would.
pub fn launch(id: &str) -> Result<(), String> {
    let apps = table();
    let app = apps
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| format!("no app {id}"))?;
    let target = wide(&format!("shell:AppsFolder\\{}", app.parsing));
    let open = wide("open");
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(open.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Values above 32 are success, as ShellExecute has always answered.
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(format!("Windows could not start {}", app.name))
    }
}

/// The id of the app a window belongs to: its entry in the Apps folder, or
/// the program's name where it has none.
pub fn app_of(window: HWND, pid: u32) -> Option<String> {
    let apps = table();
    if let Some(aumid) = window_aumid(window) {
        if let Some(app) = apps.iter().find(|a| a.aumid.as_deref() == Some(&aumid)) {
            return Some(app.id.clone());
        }
    }
    let exe = exe_of(pid)?;
    if let Some(app) = apps
        .iter()
        .find(|a| a.exe.as_deref() == Some(exe.to_lowercase().as_str()))
    {
        return Some(app.id.clone());
    }
    let stem = std::path::Path::new(&exe)
        .file_stem()?
        .to_string_lossy()
        .into_owned();
    Some(sanitize(&stem))
}

fn window_aumid(window: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(window).ok()?;
        let value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let text = string(text);
        (!text.is_empty()).then_some(text)
    }
}

/// The program a process runs.
pub fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = vec![0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(process);
        ok.then(|| {
            OsString::from_wide(&buffer[..len as usize])
                .to_string_lossy()
                .into_owned()
        })
    }
}
