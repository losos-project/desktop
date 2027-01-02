//! Where a release's files are read from.
use std::fs;
use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, WrapErr, bail, miette};

use super::download::download;
use crate::attestation::Attestation;
use crate::signature::{self, MISSING, Manifest, ReleaseKeys};

/// Where the release comes from: the channel, the channel's index of its
/// newest GitHub release, or a directory holding one, as the ISO's
/// installer takes a LOSOS-RELEASE disk.
///
/// The index is what the documentation site publishes for each channel and
/// architecture (website/release-index.js): one line per file, its size,
/// and the release asset URLs that make it up, more than one for a file of
/// 2 GiB or more, which GitHub only takes in parts.
#[derive(Debug, Clone)]
pub enum Source {
    Channel(String),
    Index(String),
    Directory(PathBuf),
}

/// The asset URLs that make up `name`, from an index's text.
#[must_use]
pub fn index_urls<'a>(index: &'a str, name: &str) -> Option<Vec<&'a str>> {
    index
        .lines()
        .find_map(|line| {
            let mut words = line.split_whitespace();
            (words.next() == Some(name)).then(|| words.skip(1).collect::<Vec<_>>())
        })
        .filter(|urls| !urls.is_empty())
}

impl Source {
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Source::Channel(url) | Source::Index(url) => url.clone(),
            Source::Directory(dir) => dir.display().to_string(),
        }
    }

    /// Whether files come over the network into the cache, where a bad one
    /// is deleted rather than kept to resume from.
    #[must_use]
    pub fn downloads(&self) -> bool {
        !matches!(self, Source::Directory(_))
    }

    /// `name` as a local file: a directory's where it is, or one downloaded
    /// into `cache`, going on from what an earlier attempt left.
    ///
    /// # Errors
    /// When a directory lacks the file, or its download fails.
    pub fn fetch(&self, name: &str, cache: &Path) -> Result<PathBuf> {
        match self {
            Source::Directory(dir) => {
                let path = dir.join(name);
                if !path.is_file() {
                    bail!("{} is not in {}", name, dir.display());
                }
                Ok(path)
            }
            Source::Channel(url) => {
                fs::create_dir_all(cache)
                    .into_diagnostic()
                    .wrap_err_with(|| cache.display().to_string())?;
                let path = cache.join(name);
                download(&format!("{url}{name}"), &path)?;
                Ok(path)
            }
            Source::Index(url) => {
                fs::create_dir_all(cache)
                    .into_diagnostic()
                    .wrap_err_with(|| cache.display().to_string())?;
                let path = cache.join(name);
                // Joined from its parts by an earlier run; the caller checks
                // its hash, and deletes it if that is wrong.
                if path.is_file() {
                    return Ok(path);
                }
                let index_path = cache.join("index");
                let _ = fs::remove_file(&index_path);
                download(url, &index_path)?;
                let index = fs::read_to_string(&index_path)
                    .into_diagnostic()
                    .wrap_err_with(|| index_path.display().to_string())?;
                let urls = index_urls(&index, name)
                    .ok_or_else(|| miette!("the channel's index at {url} has no {name}"))?;
                // Each part resumes on its own, and they are joined only
                // once all are there.
                let mut parts = Vec::new();
                for (n, part) in urls.iter().enumerate() {
                    let part_path = cache.join(format!("{name}.part-{n:02}"));
                    download(part, &part_path)?;
                    parts.push(part_path);
                }
                let partial = cache.join(format!("{name}.joining"));
                let mut out = fs::File::create(&partial)
                    .into_diagnostic()
                    .wrap_err_with(|| partial.display().to_string())?;
                for part in &parts {
                    let mut input = fs::File::open(part).into_diagnostic()?;
                    std::io::copy(&mut input, &mut out).into_diagnostic()?;
                }
                drop(out);
                fs::rename(&partial, &path).into_diagnostic()?;
                for part in parts {
                    let _ = fs::remove_file(part);
                }
                Ok(path)
            }
        }
    }

    /// SHA256SUMS and its GPG signature. Always fetched afresh: an old
    /// manifest would name a release the channel may no longer serve.
    ///
    /// # Errors
    /// When one cannot be fetched, or a signature or the attestation is missing.
    pub fn manifest(&self, cache: &Path) -> Result<Manifest> {
        let manifest = self.manifest_signed_by(cache, ReleaseKeys::built_in()?.as_ref())?;
        if let Some(attestation) = Attestation::built_in()? {
            attestation.check(&manifest.0, |address| self.attested(address, cache))?;
        }
        Ok(manifest)
    }

    /// What `address` says about the manifest: a file beside a release in a
    /// directory, for a PC without a network, or a web address.
    fn attested(&self, address: &str, cache: &Path) -> Result<Vec<u8>> {
        let path = match self {
            Source::Directory(dir) if dir.join(Attestation::file_name()).is_file() => {
                dir.join(Attestation::file_name())
            }
            _ => {
                fs::create_dir_all(cache).into_diagnostic()?;
                let path = cache.join(Attestation::file_name());
                // What an earlier try left is not gone on from.
                let _ = fs::remove_file(&path);
                download(address, &path)?;
                path
            }
        };
        fs::read(&path)
            .into_diagnostic()
            .wrap_err_with(|| path.display().to_string())
    }

    /// The same, refusing a manifest none of `keys` signed.
    ///
    /// # Errors
    /// When a file cannot be fetched, or none of `keys` signed the manifest.
    pub fn manifest_signed_by(&self, cache: &Path, keys: Option<&ReleaseKeys>) -> Result<Manifest> {
        let read = |path: PathBuf| {
            fs::read(&path)
                .into_diagnostic()
                .wrap_err_with(|| path.display().to_string())
        };
        if self.downloads() {
            for name in ["SHA256SUMS", "SHA256SUMS.gpg", signature::NAME] {
                let _ = fs::remove_file(cache.join(name));
            }
        }
        let sums = read(self.fetch("SHA256SUMS", cache)?)?;
        if let Some(keys) = keys {
            keys.verify(
                &sums,
                &read(self.fetch(signature::NAME, cache).wrap_err(MISSING)?)?,
            )?;
        }
        Ok((sums, read(self.fetch("SHA256SUMS.gpg", cache)?)?))
    }
}
