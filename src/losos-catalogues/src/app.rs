//! An app as the Store shows it.

mod xml;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct App {
    id: String,
    package: String,
    name: String,
    summary: String,
    description: String,
    developer: String,
    license: String,
    homepage: String,
    version: String,
    price: String,
    keywords: Vec<String>,
    categories: Vec<String>,
    screenshots: Vec<String>,
    icon: bool,
    checked: bool,
    problem: String,
}

/// What a source may say of an app besides its name.
pub enum Detail {
    /// An Android app's name for itself, the same in every store, by which
    /// the Store shows it once.
    Package(String),
    Summary(String),
    /// Paragraphs, with an empty line between them.
    Description(String),
    Developer(String),
    License(String),
    Homepage(String),
    Version(String),
    Price(String),
    Keywords(Vec<String>),
    /// The kind of app, when it is a game.
    Game(bool),
    /// Their addresses, of which the first six are shown.
    Screenshots(Vec<String>),
    /// Whether `icon` finds one.
    Icon(bool),
    /// Whether its download has a checksum to compare it with.
    Checked(bool),
    /// Why it cannot run in its guest, when that is known beforehand.
    Problem(String),
}

impl App {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn with(mut self, details: impl IntoIterator<Item = Detail>) -> Self {
        for detail in details {
            match detail {
                Detail::Package(package) => self.package = package,
                Detail::Summary(summary) => self.summary = summary,
                Detail::Description(text) => self.description = text,
                Detail::Developer(name) => self.developer = name,
                Detail::License(license) => self.license = license,
                Detail::Homepage(address) => self.homepage = address,
                Detail::Version(version) => self.version = version,
                Detail::Price(price) => self.price = price,
                Detail::Keywords(words) => self.keywords = words,
                Detail::Game(true) => self.categories = vec!["Game".to_owned()],
                Detail::Game(false) => self.categories = Vec::new(),
                Detail::Screenshots(mut addresses) => {
                    addresses.truncate(6);
                    self.screenshots = addresses;
                }
                Detail::Icon(has_one) => self.icon = has_one,
                Detail::Checked(checked) => self.checked = checked,
                Detail::Problem(why) => self.problem = why,
            }
        }
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}
