//! The guest's apps, as Windows' own Start menu has them: every entry of the
//! Apps folder (`shell:AppsFolder`), which has the desktop programs and the
//! Store's apps alike, each with the icon the Start menu draws.
//!
//! An app's id is its identity in Windows: the app's user model ID for a
//! Store app, the program's path for a desktop one, with anything a desktop
//! file name cannot hold turned into `_`.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use app_windows_protocol::AppInfo;
use base64::Engine;
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory,
    SHGetKnownFolderItem, SHGetKnownFolderPath, ShellExecuteW, KF_FLAG_DEFAULT,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// What Windows knows of an app besides its icon.
#[derive(Clone, Debug)]
pub struct App {
    pub id: String,
    pub name: String,
    /// What `shell:AppsFolder\` takes to start it.
    pub parsing: String,
    /// The program, lower case, for a desktop app.
    pub exe: Option<String>,
    /// The user model ID, for a Store app.
    pub aumid: Option<String>,
}

const KEEP: Duration = Duration::from_secs(60);

type Table = Option<(Instant, Vec<App>)>;

fn table_cache() -> &'static Mutex<Table> {
    static TABLE: OnceLock<Mutex<Table>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(None))
}

/// The apps, read from Windows at most once a minute.
pub fn table() -> Vec<App> {
    let mut cache = table_cache().lock().unwrap();
    if let Some((at, apps)) = cache.as_ref() {
        if at.elapsed() < KEEP {
            return apps.clone();
        }
    }
    let apps = read_table().unwrap_or_else(|e| {
        eprintln!("listing apps: {e}");
        cache.as_ref().map(|(_, a)| a.clone()).unwrap_or_default()
    });
    *cache = Some((Instant::now(), apps.clone()));
    apps
}

fn string(p: PWSTR) -> String {
    unsafe {
        let text = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        text
    }
}

/// An id from Windows' name for the app: letters, digits and `-_.`.
pub fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// `{GUID}\rest` as the folder the GUID names, and the rest after it.
fn expand_known_folder(parsing: &str) -> Option<String> {
    let rest = parsing.strip_prefix('{')?;
    let (guid, tail) = rest.split_once('}')?;
    let guid = windows::core::GUID::try_from(format!("{{{guid}}}").as_str()).ok()?;
    let folder = unsafe { SHGetKnownFolderPath(&guid, Default::default(), None) }.ok()?;
    let folder = string(folder);
    Some(format!("{folder}{tail}"))
}

fn read_table() -> windows::core::Result<Vec<App>> {
    let mut apps: Vec<App> = Vec::new();
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut item = [None];
            let mut fetched = 0;
            items.Next(&mut item, Some(&mut fetched))?;
            let Some(Some(item)) = item.into_iter().next().filter(|_| fetched == 1) else {
                break;
            };
            let Ok(name) = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(string) else {
                continue;
            };
            let Ok(parsing) = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(string) else {
                continue;
            };
            let aumid = (parsing.contains('!') && !parsing.contains('\\')).then(|| parsing.clone());
            let exe = if aumid.is_some() {
                None
            } else {
                let path = expand_known_folder(&parsing).unwrap_or_else(|| parsing.clone());
                path.to_lowercase()
                    .ends_with(".exe")
                    .then(|| path.to_lowercase())
            };
            let mut id = sanitize(&parsing);
            // Two entries can name one program; the later is told apart.
            let mut n = 1;
            while apps.iter().any(|a| a.id == id) {
                n += 1;
                id = format!("{}.{n}", sanitize(&parsing));
            }
            apps.push(App {
                id,
                name,
                parsing,
                exe,
                aumid,
            });
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    Ok(apps)
}

/// The apps with their icons, as the host lists them.
pub fn installed() -> Vec<AppInfo> {
    static ICONS: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let icons = ICONS.get_or_init(|| Mutex::new(HashMap::new()));
    let apps = table();
    let folder: Option<IShellItem> =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }.ok();
    apps.into_iter()
        .map(|app| {
            let mut cache = icons.lock().unwrap();
            let icon = cache
                .entry(app.id.clone())
                .or_insert_with(|| folder.as_ref().and_then(|f| icon(f, &app)))
                .clone();
            AppInfo {
                id: app.id,
                name: app.name,
                icon,
            }
        })
        .collect()
}

/// The app's icon as a PNG, base64, the size the Start menu's big tiles use.
fn icon(folder: &IShellItem, app: &App) -> Option<String> {
    unsafe {
        let name = wide(&app.parsing);
        let item: IShellItem = windows::Win32::UI::Shell::SHCreateItemFromRelativeName(
            folder,
            PCWSTR(name.as_ptr()),
            None,
        )
        .ok()?;
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let bitmap = factory
            .GetImage(
                SIZE { cx: 128, cy: 128 },
                SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
            )
            .ok()?;
        let (width, height, rgba) = rgba_of(bitmap)?;
        let _ = DeleteObject(bitmap.into());
        let mut png_bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
        Some(base64::engine::general_purpose::STANDARD.encode(png_bytes))
    }
}

/// A bitmap's pixels as straight (not premultiplied) RGBA.
unsafe fn rgba_of(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    if GetObjectW(
        bitmap.into(),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut info as *mut _ as *mut _),
    ) == 0
    {
        return None;
    }
    let (width, height) = (info.bmWidth as u32, info.bmHeight as u32);
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            // Negative: rows from the top.
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let dc = GetDC(None);
    let rows = GetDIBits(
        dc,
        bitmap,
        0,
        height,
        Some(pixels.as_mut_ptr() as *mut _),
        &mut header,
        DIB_RGB_COLORS,
    );
    ReleaseDC(None, dc);
    if rows == 0 {
        return None;
    }
    for p in pixels.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        let (b, g, r) = (u32::from(p[0]), u32::from(p[1]), u32::from(p[2]));
        // Windows hands icons premultiplied.
        let straight = |v: u32| {
            if a == 0 || a == 255 {
                v
            } else {
                (v * 255 / a).min(255)
            }
        };
        p[0] = straight(r) as u8;
        p[1] = straight(g) as u8;
        p[2] = straight(b) as u8;
    }
    Some((width, height, pixels))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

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

/// The clipboard's change count, and its text if it has some.
pub fn clipboard() -> (u64, Option<String>) {
    const CF_UNICODETEXT: u32 = 13;
    let count = u64::from(unsafe { GetClipboardSequenceNumber() });
    unsafe {
        // Another program may have it open for a moment.
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if !opened {
            return (count, None);
        }
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|handle| {
            let at = GlobalLock(windows::Win32::Foundation::HGLOBAL(handle.0));
            if at.is_null() {
                return None;
            }
            let mut len = 0;
            let text = at as *const u16;
            while *text.add(len) != 0 {
                len += 1;
            }
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
            let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(handle.0));
            Some(text)
        });
        let _ = CloseClipboard();
        (count, text)
    }
}

pub fn set_clipboard(text: &str) {
    const CF_UNICODETEXT: u32 = 13;
    let units = wide(text);
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
            let at = GlobalLock(memory);
            if !at.is_null() {
                std::ptr::copy_nonoverlapping(units.as_ptr(), at as *mut u16, units.len());
                let _ = GlobalUnlock(memory);
                let _ = SetClipboardData(
                    CF_UNICODETEXT,
                    Some(windows::Win32::Foundation::HANDLE(memory.0)),
                );
            }
        }
        let _ = CloseClipboard();
    }
}
