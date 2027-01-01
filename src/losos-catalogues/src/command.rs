//! The command line. `search` and `about` print AppStream XML, the form
//! `fetch` saves and Flathub uses, so the Store reads every app the same way.

use crate::{
    app::App, appgallery::AppGallery, apple::AppleStore, error::Error, fetch::Fetch, guest::Guest,
    http::Client, icon::Icon, install::Install, play::Play, route::Route, screenshot::Screenshot,
    shelf::Shelf, source::Source, winget::Winget,
};

pub enum Command {
    /// `fetch [SOURCE...]` downloads the lists of apps.
    Fetch(Vec<Source>),
    /// `search SOURCE WORDS` asks a store that has no list.
    Search(Source, String),
    /// `about SOURCE ID` prints an app with all its details.
    About(Source, String),
    /// `icon SOURCE ID` prints the file its icon is in.
    Icon(Source, String),
    /// `screenshot SOURCE ADDRESS` does the same for a screenshot.
    Screenshot(Source, String),
    /// `install SOURCE ID` puts it into its guest.
    Install(Source, String),
    /// `page SOURCE ID` opens it in the guest's own store.
    Page(Source, String),
    /// `route` prints how it connects: directly or through Tor.
    Route,
    /// `proxy` prints the proxy it connects through, or nothing. The Store
    /// asks for it to read developers' sites the same way.
    Proxy,
}

impl Command {
    pub fn parse(args: &[String]) -> Option<Self> {
        let (verb, rest) = args.split_first()?;
        if verb == "fetch" {
            let named: Option<Vec<_>> = rest.iter().map(|key| Source::named(key)).collect();
            let sources = named?;
            return Some(Self::Fetch(if sources.is_empty() {
                Source::listed().to_vec()
            } else {
                sources
            }));
        }
        if verb == "route" && rest.is_empty() {
            return Some(Self::Route);
        }
        if verb == "proxy" && rest.is_empty() {
            return Some(Self::Proxy);
        }
        let [source, what] = rest else {
            return None;
        };
        let source = Source::named(source)?;
        let known = match verb.as_str() {
            "search" => true,
            "screenshot" => Screenshot::is_of(source, what),
            _ => source.names(what),
        };
        if !known {
            return None;
        }
        let what = what.clone();
        match verb.as_str() {
            "search" => Some(Self::Search(source, what)),
            "about" => Some(Self::About(source, what)),
            "icon" => Some(Self::Icon(source, what)),
            "screenshot" => Some(Self::Screenshot(source, what)),
            "install" => Some(Self::Install(source, what)),
            "page" => Some(Self::Page(source, what)),
            _ => None,
        }
    }

    pub fn run(self) -> Result<(), Error> {
        let route = Route::chosen();
        match self {
            Self::Route => {
                println!("{route}");
                return Ok(());
            }
            Self::Proxy => {
                println!("{}", route.proxy().unwrap_or_default());
                return Ok(());
            }
            _ => {}
        }
        let client = Client::new(route)?;
        match self {
            Self::Fetch(sources) => Fetch::new(&client).all(&sources),
            Self::Search(source, words) => {
                let apps = match source {
                    Source::Play => Play::new(&client).search(&words)?,
                    Source::AppGallery => AppGallery::open(&client)?.search(&words)?,
                    // The Store searches the lists it has on its own.
                    source if Source::listed().contains(&source) => {
                        return Err(Error::Unsupported(source.title()));
                    }
                    source => AppleStore::new(&client, source).search(&words)?,
                };
                print!("{}", App::catalogue(source, &apps));
                Ok(())
            }
            Self::About(source, id) => {
                let app = match source {
                    Source::Play => Play::new(&client).about(&id)?,
                    Source::AppGallery => AppGallery::open(&client)?.about(&id)?,
                    Source::Winget => {
                        let lead = Shelf::of(source).lead(&id)?;
                        Winget::new(&client).about(&id, &lead)?
                    }
                    // Their lists have everything already.
                    source if Source::listed().contains(&source) => {
                        return Err(Error::Unsupported(source.title()));
                    }
                    source => AppleStore::new(&client, source).about(&id)?,
                };
                print!("{}", App::catalogue(source, &[app]));
                Ok(())
            }
            Self::Icon(source, id) => {
                println!("{}", Icon::new(&client).file(source, &id)?.display());
                Ok(())
            }
            Self::Screenshot(source, address) => {
                let file = Screenshot::file(&client, source, &address)?;
                println!("{}", file.display());
                Ok(())
            }
            Self::Install(source, id) => Install::new(&client).run(source, &id),
            Self::Page(source, id) => Guest::of(source.platform()).page(source, &id),
            Self::Route | Self::Proxy => Ok(()),
        }
    }
}
