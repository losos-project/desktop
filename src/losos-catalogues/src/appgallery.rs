//! Huawei's AppGallery, asked the way its own website asks: without an
//! account, one search or one app at a time (docs/store.md, "AppGallery").

use serde_json::Value;

use crate::{
    app::{App, Detail},
    digest::Digest,
    error::Error,
    http::Client,
    lead::Part,
    locale::Locale,
    shelf::Shelf,
    source::Source,
    words::Words,
};

pub struct AppGallery<'a> {
    client: &'a Client,
    locale: Locale,
    /// The pass any visitor is given for a quarter of an hour.
    pass: String,
}

impl<'a> AppGallery<'a> {
    pub fn open(client: &'a Client) -> Result<Self, Error> {
        let form = [("Content-Type", "application/json".to_owned())];
        let url = format!("{}/webedge/getInterfaceCode", Self::address());
        let answer = client.post(&url, &form, b"{}", 1)?;
        Ok(Self {
            client,
            locale: Locale::of_session(),
            pass: serde_json::from_slice(&answer).map_err(|e| Self::wrong(&e))?,
        })
    }

    fn address() -> &'static str {
        "https://web-dre.hispace.dbankcloud.com/edge"
    }

    pub fn search(&self, words: &str) -> Result<Vec<App>, Error> {
        let answer = self.ask(&format!("searchApp|{words}"))?;
        Ok(Self::cards(&answer).filter_map(Self::found).collect())
    }

    pub fn about(&self, id: &str) -> Result<App, Error> {
        Self::app(&self.ask(&format!("app|{id}"))?)
            .ok_or_else(|| Error::Unknown(id.to_owned(), "AppGallery"))
    }

    pub fn icon(&self, id: &str) -> Result<Option<String>, Error> {
        let answer = self.ask(&format!("app|{id}"))?;
        let icon = Self::one(&answer, "sha256").map(|card| Self::text(card, "icon"));
        Ok(icon.filter(|url| !url.is_empty()))
    }

    pub fn part(&self, id: &str) -> Result<Part, Error> {
        let answer = self.ask(&format!("app|{id}"))?;
        let part = Self::file(id, &answer)?;
        // IzzyOnDroid hands out the makers' own files, so where it has the
        // app too, the two are signed alike. Asked of its list, not online.
        let signer = Self::one(&answer, "package").and_then(|card| {
            let known = Shelf::of(Source::Izzy).lead(&Self::text(card, "package"));
            known.ok()?.signer()
        });
        Ok(part.signed(signer))
    }

    /// The file and the digest AppGallery lists for it.
    pub fn file(id: &str, answer: &Value) -> Result<Part, Error> {
        let card = Self::one(answer, "sha256")
            .ok_or_else(|| Error::Unknown(id.to_owned(), "AppGallery"))?;
        if !matches!(Self::text(card, "price").as_str(), "" | "0") {
            return Err(Error::Unsupported("a paid app from AppGallery"));
        }
        let sha256 = Digest::hex(&Self::text(card, "sha256"))
            .ok_or_else(|| Error::Unexpected("AppGallery", "an app without a digest".into()))?;
        let url = format!("https://appgallery.cloud.huawei.com/appdl/{id}");
        Ok(Part::new(url, Some(sha256)).sized(card.get("size").and_then(Value::as_u64)))
    }

    fn ask(&self, what: &str) -> Result<Value, Error> {
        let what = Words::of(what).encoded();
        let (country, language) = (self.locale.country(), self.locale.name());
        let url = format!(
            "{}/uowap/index?method=internal.getTabDetail&serviceType=20&reqPageNum=1\
             &maxResults=25&version=10.0.0&uri={what}&zone={country}&locale={language}",
            Self::address()
        );
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let pass = format!("{}_{}", self.pass, now.unwrap_or_default().as_millis());
        let answer = self
            .client
            .get_with(&url, &[("Interface-Code", pass)], 16)?;
        serde_json::from_slice(&answer).map_err(|e| Self::wrong(&e))
    }

    /// An answer is a page of cards. The website draws them; the Store needs
    /// the ones that say something of an app.
    fn cards(answer: &Value) -> impl Iterator<Item = &Value> {
        let rows = answer.get("layoutData").and_then(Value::as_array);
        rows.into_iter()
            .flatten()
            .filter_map(|row| row.get("dataList")?.as_array())
            .flatten()
    }

    /// The first card with such a field, which is the app's own: other apps
    /// it recommends are deeper inside.
    fn one<'v>(answer: &'v Value, field: &str) -> Option<&'v Value> {
        Self::cards(answer).find(|card| card.get(field).is_some_and(|value| !value.is_null()))
    }

    pub fn app(answer: &Value) -> Option<App> {
        let field = |name| Self::one(answer, name).map(|card| Self::text(card, name));
        let app = Self::found(Self::one(answer, "sha256")?)?;
        let shots = Self::one(answer, "images")
            .and_then(|card| card.get("images")?.as_array())
            .into_iter()
            .flatten();
        Some(app.with([
            Detail::Description(Words::of(&field("appIntro").unwrap_or_default()).plain()),
            Detail::Developer(field("developer").unwrap_or_default()),
            Detail::Screenshots(shots.filter_map(Value::as_str).map(str::to_owned).collect()),
        ]))
    }

    pub fn found(card: &Value) -> Option<App> {
        let text = |name| Self::text(card, name);
        let id = text("appid");
        let known = Source::AppGallery.names(&id) && !text("package").is_empty();
        let price = Some(text("price")).filter(|price| price != "0");
        let either = |one, other| {
            Some(text(one))
                .filter(|one| !one.is_empty())
                .unwrap_or_else(|| text(other))
        };
        known.then(|| {
            App::new(id, text("name")).with([
                Detail::Package(text("package")),
                Detail::Summary(Words::of(&either("memo", "editorDescribe")).line()),
                Detail::Version(either("appVersionName", "versionName")),
                Detail::Keywords(
                    Some(text("kindName"))
                        .filter(|word| !word.is_empty())
                        .into_iter()
                        .collect(),
                ),
                Detail::Price(price.unwrap_or_default()),
                Detail::Icon(!text("icon").is_empty()),
                Detail::Checked(!text("sha256").is_empty()),
            ])
        })
    }

    fn text(card: &Value, name: &str) -> String {
        let text = card.get(name).and_then(Value::as_str);
        text.unwrap_or_default().trim().to_owned()
    }

    fn wrong(error: &serde_json::Error) -> Error {
        Error::Unexpected("AppGallery", error.to_string())
    }
}
