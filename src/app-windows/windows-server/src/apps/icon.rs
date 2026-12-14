//! The apps with their icons.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use app_windows_protocol::AppInfo;
use base64::Engine;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::UI::Shell::{
    FOLDERID_AppsFolder, IShellItem, IShellItemImageFactory, SHGetKnownFolderItem, KF_FLAG_DEFAULT,
    SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};

use super::{table, wide, App};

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
pub(super) fn icon(folder: &IShellItem, app: &App) -> Option<String> {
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
