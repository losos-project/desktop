//! The command line.

use crate::{
    app::App, appgallery::AppGallery, apple::AppleStore, error::Error, fetch::Fetch, guest::Guest,
    http::Client, icon::Icon, install::Install, play::Play, route::Route, screenshot::Screenshot,
    shelf::Shelf, source::Source, winget::Winget,
};

pub enum Command {
    Fetch(Vec<Source>),
    Search(Source, String),
    About(Source, String),
    Icon(Source, String),
    Screenshot(Source, String),
    Install(Source, String),
    Page(Source, String),
    Route,
}

impl Command {
    pub fn parse(args: &[String]) -> Option<Self> {
        let (verb, rest) = args.split_first()?;
        if verb == "fetch" {
            let named: Option<Vec<_>> = rest.iter().map(|key| Source::named(key)).collect();
            let sources = named?;
            return Some(Self::Fetch(if sources.is_empty() {
                Source::LISTED.to_vec()
            } else {
                sources
            }));
        }
        if verb == "route" && rest.is_empty() {
            return Some(Self::Route);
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
        if matches!(self, Self::Route) {
            println!("{route}");
            return Ok(());
        }
        let client = Client::new(route)?;
        match self {
            Self::Fetch(sources) => Fetch::new(&client).all(&sources),
            Self::Search(source, words) => {
                let apps = match source {
                    Source::Play => Play::new(&client).search(&words)?,
                    Source::AppGallery => AppGallery::open(&client)?.search(&words)?,
                    // The Store searches the lists it has on its own.
                    source if Source::LISTED.contains(&source) => {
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
                    source if Source::LISTED.contains(&source) => {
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
            Self::Route => Ok(()),
        }
    }
}
