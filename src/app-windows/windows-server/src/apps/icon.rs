//! The apps with their icons.

use app_server_core::Locked;
use app_windows_protocol::AppInfo;

use super::{App, Apps};

impl Apps {
    /// The apps with their icons, as the host lists them.
    pub fn installed(&self) -> Vec<AppInfo> {
        self.table()
            .into_iter()
            .map(|app| {
                let icon = self
                    .icons
                    .locked()
                    .entry(app.id.clone())
                    .or_insert_with(|| Self::icon(&app))
                    .clone();
                AppInfo {
                    id: app.id,
                    name: app.name,
                    icon,
                    opens: app.opens,
                }
            })
            .collect()
    }

    /// The program's icon as a PNG, base64. Store apps have none here.
    fn icon(app: &App) -> Option<String> {
        windows_icons::get_icon_base64_by_path(app.path.as_deref()?).ok()
    }
}
