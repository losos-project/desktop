//! Downloading the lists, each on its own: one server that is down leaves
//! the others' new lists and its own old one.

use std::thread;

use crate::{
    android::Repository, error::Error, homebrew::Homebrew, http::Client, shelf::Shelf,
    source::Source, winget::Winget,
};

pub struct Fetch<'a> {
    client: &'a Client,
}

impl<'a> Fetch<'a> {
    pub fn new(client: &'a Client) -> Self {
        Self { client }
    }

    pub fn all(&self, sources: &[Source]) -> Result<(), Error> {
        let results: Vec<_> = thread::scope(|scope| {
            let running: Vec<_> = sources
                .iter()
                .map(|source| (*source, scope.spawn(|| self.one(*source))))
                .collect();
            running
                .into_iter()
                .map(|(source, thread)| (source, thread.join()))
                .collect()
        });
        let mut last = Ok(());
        for (source, result) in results {
            match result {
                Ok(Ok(None)) => println!("{}: unchanged", source.title()),
                Ok(Ok(Some(count))) => println!("{}: {count} apps", source.title()),
                Ok(Err(error)) => {
                    eprintln!("{}: keeping the last list: {error}", source.title());
                    last = Err(error);
                }
                Err(_) => {
                    last = Err(Error::Unexpected(
                        source.title(),
                        "the reader stopped".into(),
                    ));
                }
            }
        }
        last
    }

    fn one(&self, source: Source) -> Result<Option<usize>, Error> {
        let kept = Shelf::of(source);
        let list = match source {
            Source::FDroid | Source::Izzy => Repository::new(self.client, source).fetch(&kept)?,
            Source::Winget => Winget::new(self.client).fetch(&kept)?,
            Source::Homebrew => Homebrew::new(self.client).fetch(&kept)?,
            _ => return Err(Error::Unsupported(source.title())),
        };
        let Some((listing, stamp)) = list else {
            return Ok(None);
        };
        // A list without apps is a format that changed, not a store that
        // emptied.
        if listing.is_empty() {
            return Err(Error::Unexpected(
                source.title(),
                "a list without apps".into(),
            ));
        }
        kept.put(&listing, &stamp)?;
        Ok(Some(listing.len()))
    }
}
