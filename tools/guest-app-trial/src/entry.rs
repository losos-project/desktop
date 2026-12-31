//! Which of the system's apps a package has brought.

use app_windows_protocol::AppInfo;

/// An app in the server's list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    id: String,
    name: String,
}

impl Entry {
    fn of(app: &AppInfo) -> Self {
        Self {
            id: app.id.clone(),
            name: app.name.clone(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn named(apps: &[AppInfo], name: &str) -> Option<Self> {
        apps.iter().find(|app| app.name == name).map(Self::of)
    }

    /// The one of `package` that a person would open: among those that weren't
    /// there `before`, the one whose name has the most of the package's. A
    /// runner has some apps from the start, which then have to match.
    pub fn brought(package: &str, before: &[AppInfo], after: &[AppInfo]) -> Option<Self> {
        let is_new = |app: &&AppInfo| !before.iter().any(|old| old.id == app.id);
        let apps = after.iter().filter(|app| !Self::is_beside(&app.name));
        let new = apps.clone().filter(is_new);
        let known = apps.filter(|app| Self::shared(package, app) > 0);
        Self::best(package, new)
            .or_else(|| Self::best(package, known))
            .map(Self::of)
    }

    fn best<'a>(package: &str, apps: impl Iterator<Item = &'a AppInfo>) -> Option<&'a AppInfo> {
        // The app itself has the shortest name: "LibreOffice" and "LibreOffice Math".
        apps.max_by_key(|app| {
            let shortness = usize::MAX - app.name.len();
            (Self::shared(package, app), shortness)
        })
    }

    /// How many letters of the package's name the app's name has.
    fn shared(package: &str, app: &AppInfo) -> usize {
        let plain = |text: &str| -> String {
            let letters = text.chars().filter(|c| c.is_alphanumeric());
            letters.flat_map(char::to_lowercase).collect()
        };
        let name = plain(&app.name);
        let parts = package.split(['.', '-']).map(plain);
        parts
            .filter(|part| part.len() > 1 && name.contains(part.as_str()))
            .map(|part| part.len())
            .sum()
    }

    /// What installers put beside an app in the Start menu.
    fn is_beside(name: &str) -> bool {
        let name = name.to_lowercase();
        let beside = [
            "uninstall",
            "help",
            "website",
            "web site",
            "documentation",
            "manual",
            "readme",
            "release notes",
            "license",
            "reset",
            "safe mode",
        ];
        beside.iter().any(|word| name.contains(word))
    }
}

#[cfg(test)]
mod tests;
