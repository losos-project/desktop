//! One app: the folder it is, and what its Info.plist says.

use std::path::{Path, PathBuf};

use app_windows_protocol::AppInfo;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use plist::{Dictionary, Value};

use crate::icon::Icon;

/// An app bundle.
#[derive(Clone, Debug)]
pub struct Bundle {
    path: PathBuf,
    id: String,
    name: String,
    info: Dictionary,
}

impl Bundle {
    /// The app at `path`, unless it is none, is hidden, or never shows in the
    /// Dock, as agents and helpers do not.
    pub fn read(path: &Path) -> Option<Self> {
        let stem = path.file_stem()?.to_str()?;
        if path.extension()? != "app" || stem.starts_with('.') {
            return None;
        }
        let info = Value::from_file(path.join("Contents/Info.plist"))
            .ok()?
            .into_dictionary()?;
        if ["LSUIElement", "LSBackgroundOnly"]
            .iter()
            .any(|key| Self::is_on(&info, key))
        {
            return None;
        }
        let text = |key: &str| info.get(key).and_then(Value::as_string).map(str::to_owned);
        Some(Self {
            path: path.to_owned(),
            id: text("CFBundleIdentifier")?,
            name: text("CFBundleDisplayName")
                .or_else(|| text("CFBundleName"))
                .unwrap_or_else(|| stem.to_owned()),
            info,
        })
    }

    /// Whether a key is set, which old apps write as text.
    fn is_on(info: &Dictionary, key: &str) -> bool {
        info.get(key).is_some_and(|value| {
            let text = value.as_string().unwrap_or_default();
            value.as_boolean() == Some(true) || matches!(text, "1" | "YES" | "true")
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The program that is the app.
    pub fn program(&self) -> PathBuf {
        let name = self.text("CFBundleExecutable");
        self.path
            .join("Contents/MacOS")
            .join(name.unwrap_or(&self.name))
    }

    /// The app as the PC lists it.
    pub fn info(&self) -> AppInfo {
        AppInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            icon: self.icon().map(|png| STANDARD.encode(png)),
            opens: Vec::new(),
        }
    }

    /// Its icon as a PNG. The file's name may leave out `.icns`, and
    /// `PureDarwin` puts a PNG beside one that it cannot use.
    fn icon(&self) -> Option<Vec<u8>> {
        let resources = self.path.join("Contents/Resources");
        let name = self.text("CFBundleIconFile")?;
        let files = [name, &format!("{name}.icns"), "AppIcon.png"];
        files.into_iter().find_map(|file| {
            let bytes = std::fs::read(resources.join(file)).ok()?;
            Icon(&bytes).png().map(<[u8]>::to_vec)
        })
    }

    fn text(&self, key: &str) -> Option<&str> {
        self.info.get(key).and_then(Value::as_string)
    }
}
