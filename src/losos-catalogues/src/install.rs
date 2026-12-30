//! Installing: find the files, download them, compare them with their
//! digests, and hand them to the guest.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    appgallery::AppGallery,
    digest::Digest,
    error::Error,
    guest::Guest,
    http::Client,
    icon::Icon,
    lead::Part,
    play::{Device, Play},
    shelf::Shelf,
    signer::Signer,
    sniff::Sniff,
    source::{Platform, Source},
    winget::Winget,
};

pub struct Install<'a> {
    client: &'a Client,
}

/// How much of all the files is here, printed as Flatpak prints it, which
/// the Store reads.
struct Progress {
    done: u64,
    whole: u64,
    shown: Option<u64>,
}

impl<'a> Install<'a> {
    pub fn new(client: &'a Client) -> Self {
        Self { client }
    }

    pub fn run(&self, source: Source, id: &str) -> Result<(), Error> {
        let guest = Guest::of(source.platform());
        // Before the download, which can be large and for nothing.
        guest.ready()?;
        let parts = self.parts(source, id)?;
        let folder = Icon::cache()
            .join("downloads")
            .join(std::process::id().to_string());
        fs::create_dir_all(&folder).map_err(|e| Error::File(folder.clone(), e))?;
        let taken = self
            .download(&parts, &folder, source, id)
            .and_then(|files| {
                println!("Installing");
                guest.take(&files)
            });
        let _ = fs::remove_dir_all(&folder);
        taken
    }

    fn parts(&self, source: Source, id: &str) -> Result<Vec<Part>, Error> {
        match source {
            Source::Play => Play::new(self.client).parts(id, &Device::of_guest()?),
            Source::AppGallery => Ok(vec![AppGallery::open(self.client)?.part(id)?]),
            Source::Winget => {
                let lead = Shelf::of(source).lead(id)?;
                Ok(vec![Winget::new(self.client).part(id, &lead)?])
            }
            Source::FDroid | Source::Izzy | Source::Homebrew => {
                let lead = Shelf::of(source).lead(id)?;
                Ok(vec![Part {
                    sha256: Digest::hex(&lead.sha256),
                    signer: Digest::hex(&lead.signer),
                    url: lead.url,
                    size: None,
                }])
            }
            _ => Err(Error::Unsupported(source.title())),
        }
    }

    fn download(
        &self,
        parts: &[Part],
        folder: &Path,
        source: Source,
        id: &str,
    ) -> Result<Vec<PathBuf>, Error> {
        let mut progress = Progress {
            done: 0,
            whole: parts.iter().filter_map(|part| part.size).sum(),
            shown: None,
        };
        let mut files = Vec::new();
        for (number, part) in parts.iter().enumerate() {
            let new = folder.join(format!("part-{number}"));
            let mut here = 0;
            let digest = self.client.save(&part.url, &new, |done, size| {
                here = done;
                progress.show(done, size);
            })?;
            progress.done += here;
            if part.sha256.is_some_and(|sha256| sha256 != digest) {
                return Err(Error::Checksum);
            }
            if let Some(signer) = part.signer
                && Signer::of(&new)? != signer
            {
                return Err(Error::OtherSigner);
            }
            let ending = match source.platform() {
                Platform::Android => "apk".to_owned(),
                _ => Sniff::ending(&new, &part.url),
            };
            // The name the person sees in the guest's Downloads.
            let name = match (number, ending.as_str()) {
                (0, "") => id.to_owned(),
                (0, ending) => format!("{id}.{ending}"),
                (number, ending) => format!("{id}-{number}.{ending}"),
            };
            let file = folder.join(name);
            fs::rename(&new, &file).map_err(|e| Error::File(file.clone(), e))?;
            files.push(file);
        }
        Ok(files)
    }
}

impl Progress {
    fn show(&mut self, here: u64, size: Option<u64>) {
        let whole = if self.whole > 0 {
            self.whole
        } else {
            size.unwrap_or_default()
        };
        let percent = ((self.done + here) * 100).checked_div(whole);
        if let Some(percent) = percent.map(|percent| percent.min(100))
            && self.shown != Some(percent)
        {
            println!("Downloading {percent}%");
            self.shown = Some(percent);
        }
    }
}
