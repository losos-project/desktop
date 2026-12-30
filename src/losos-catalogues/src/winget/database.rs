//! The index: a package with a SQLite database in it.

use std::collections::HashSet;

use serde::Deserialize;

use crate::{
    app::{App, Detail},
    edition::Edition,
    error::Error,
    lead::Lead,
    scratch::Scratch,
    shelf::Listing,
    source::Source,
    tool::Tool,
};

use super::window::Window;

/// One app, as the question below asks for it.
#[derive(Deserialize)]
struct Row {
    id: String,
    name: String,
    moniker: Option<String>,
    latest_version: String,
    hash: Option<String>,
    /// Whether Windows lists it among its installed apps afterwards.
    listed: i64,
    commands: i64,
    tags: Option<String>,
}

pub struct Database;

impl Database {
    pub fn listing(package: &[u8]) -> Result<Listing, Error> {
        Ok(Self::apps(Self::rows(package)?))
    }

    /// Each table is read once: they have no index by app.
    fn question() -> &'static str {
        "\
        WITH l AS (SELECT package FROM productcodes2 UNION SELECT package FROM pfns2 \
        UNION SELECT package FROM upgradecodes2), \
        c AS (SELECT DISTINCT package FROM commands2_map), \
        t AS (SELECT m.package, group_concat(n.tag, char(10)) AS tags \
        FROM tags2_map m JOIN tags2 n ON n.rowid = m.tag GROUP BY m.package) \
        SELECT p.id, p.name, p.moniker, p.latest_version, lower(hex(p.hash)) AS hash, \
        p.rowid IN l AS listed, p.rowid IN c AS commands, t.tags \
        FROM packages p LEFT JOIN t ON t.package = p.rowid"
    }

    fn rows(package: &[u8]) -> Result<Vec<Row>, Error> {
        let scratch = Scratch::new("winget")?;
        let package = scratch.write("source2.msix", package)?;
        let bytes = Tool::named("unzip").output(&["-p", &package, "Public/index.db"])?;
        let database = scratch.write("index.db", &bytes)?;
        let json =
            Tool::named("sqlite3").output(&["-readonly", "-json", &database, Self::question()])?;
        serde_json::from_slice(&json).map_err(|e| Error::Unexpected("winget", e.to_string()))
    }

    fn apps(rows: Vec<Row>) -> Listing {
        let ids: HashSet<String> = rows.iter().map(|row| row.id.clone()).collect();
        let apps = rows
            .into_iter()
            .filter(|row| !row.is_translation(&ids) && row.has_window())
            .filter_map(Row::listed)
            .map(|(app, lead)| (Edition::winget(app.id()), (app, lead)))
            .collect();
        Edition::newest(apps)
    }
}

impl Row {
    /// `Mozilla.Firefox.sk` is `Mozilla.Firefox` in Slovak.
    fn is_translation(&self, ids: &HashSet<String>) -> bool {
        let Some((parent, language)) = self.id.rsplit_once('.') else {
            return false;
        };
        let mut parts = language.split('-');
        let is_language = parts.next().is_some_and(|part| {
            (2..=3).contains(&part.len()) && part.chars().all(|c| c.is_ascii_lowercase())
        }) && parts
            .all(|part| (2..=5).contains(&part.len()) && part.chars().all(char::is_alphabetic));
        is_language && ids.contains(parent)
    }

    fn has_window(&self) -> bool {
        let tags = self.tags().map(str::to_lowercase).collect();
        Window::new(&self.name, tags, self.listed != 0, self.commands != 0).is_app()
    }

    fn tags(&self) -> impl Iterator<Item = &str> {
        self.tags.as_deref().unwrap_or_default().lines()
    }

    fn listed(self) -> Option<(App, Lead)> {
        if !Source::Winget.names(&self.id) {
            return None;
        }
        let keywords = self
            .tags()
            .chain(self.moniker.as_deref())
            .map(str::to_owned)
            .collect();
        // Its list of versions says where the file is.
        let lead = Lead::new(String::new(), self.hash.filter(|hash| hash.len() == 64)?);
        let developer = self.id.split('.').next().unwrap_or_default().to_owned();
        // Its English version stands for all of them.
        let app = App::new(self.id, self.name.trim_end_matches(" (en-US)")).with([
            Detail::Developer(developer),
            Detail::Version(self.latest_version),
            Detail::Keywords(keywords),
            Detail::Icon(true),
            Detail::Checked(true),
        ]);
        Some((app, lead))
    }
}
