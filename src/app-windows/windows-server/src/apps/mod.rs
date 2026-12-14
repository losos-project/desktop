//! The guest's apps, as Windows' own Start menu has them: every entry of the
//! Apps folder (`shell:AppsFolder`), which has the desktop programs and the
//! Store's apps alike, each with the icon the Start menu draws.
//!
//! An app's id is its identity in Windows: the app's user model ID for a
//! Store app, the program's path for a desktop one, with anything a desktop
//! file name cannot hold turned into `_`.

mod clipboard;
mod icon;
mod identify;
mod system;

pub use clipboard::{clipboard, set_clipboard};
pub use icon::installed;
pub use identify::{app_of, exe_of, launch};
pub use system::{computer_name, system_version};

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::PWSTR;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
    SHGetKnownFolderPath, KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};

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

pub(crate) fn string(p: PWSTR) -> String {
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

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
