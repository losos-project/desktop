//! Which packages are opened, and in which of CI's jobs.

use std::{collections::BTreeMap, fs, path::Path};

use serde::Serialize;

use super::{System, package::Package};
use crate::Failure;

/// A job of the matrix.
#[derive(Debug, Eq, PartialEq, Serialize)]
struct Job {
    system: &'static str,
    number: usize,
    packages: String,
}

/// The lists that `tools/app-trial/packages` makes, each with a package's
/// name at the start of a line.
pub struct Choice {
    /// The most used first.
    popular: String,
    /// The entry of the package's app.
    apps: String,
    /// Where each system's packages are.
    urls: [String; 2],
    /// The packages that makers offer themselves, after the system.
    makers: String,
}

impl Choice {
    pub fn read(lists: &Path, makers: &Path) -> Result<Self, Failure> {
        let list = |name: &str| fs::read_to_string(lists.join(name));
        let [ubuntu, fedora] = System::all();
        Ok(Self {
            popular: list("popular")?,
            apps: list("apps")?,
            urls: [list(ubuntu.name())?, list(fedora.name())?],
            makers: fs::read_to_string(makers)?,
        })
    }

    /// Prints the matrix, with `each` packages in a job: those in `named`,
    /// such as `ubuntu.gimp`, or the makers' own and the `count` most used.
    pub fn divide(&self, count: usize, each: usize, named: &[&str]) -> Result<(), Failure> {
        let jobs = self.jobs(count, each, named)?;
        println!("{}", serde_json::json!({ "include": jobs }));
        Ok(())
    }

    fn jobs(&self, count: usize, each: usize, named: &[&str]) -> Result<Vec<Job>, Failure> {
        let mut jobs = Vec::new();
        for (system, urls) in System::all().into_iter().zip(&self.urls) {
            let urls = Self::map(urls);
            let packages = if named.is_empty() {
                self.most_used(system, &urls, count)?
            } else {
                self.named(system, &urls, named)?
            };
            if packages.is_empty() && named.is_empty() {
                return Err(format!("there are no apps for {}", system.name()).into());
            }
            for (number, packages) in packages.chunks(each.max(1)).enumerate() {
                let words: Vec<String> = packages.iter().map(Package::words).collect();
                jobs.push(Job {
                    system: system.name(),
                    number: number + 1,
                    packages: words.join(" "),
                });
            }
        }
        if jobs.is_empty() {
            return Err("there are no apps".into());
        }
        Ok(jobs)
    }

    fn most_used(
        &self,
        system: System,
        urls: &BTreeMap<&str, &str>,
        count: usize,
    ) -> Result<Vec<Package>, Failure> {
        let apps = Self::map(&self.apps);
        let popular = self.popular.lines().map(str::trim).filter_map(|name| {
            let (entry, url) = (apps.get(name)?, urls.get(name)?);
            Some(Package::new(name, entry, url))
        });
        let makers = self.makers(system);
        let makers = makers.map(|(name, url)| Package::new(name, "-", url));
        // A small run has one of theirs.
        let makers = makers.take(count.div_ceil(3));
        makers.chain(popular.take(count)).collect()
    }

    fn named(
        &self,
        system: System,
        urls: &BTreeMap<&str, &str>,
        named: &[&str],
    ) -> Result<Vec<Package>, Failure> {
        let (apps, makers) = (Self::map(&self.apps), self.makers(system));
        let makers: BTreeMap<&str, &str> = makers.collect();
        let named = named
            .iter()
            .filter_map(|id| id.strip_prefix(system.name())?.strip_prefix('.'));
        let package = |name: &str| match (makers.get(name), urls.get(name)) {
            (Some(url), _) => Package::new(name, "-", url),
            (None, Some(url)) => Package::new(name, apps.get(name).unwrap_or(&"-"), url),
            (None, None) => Err(format!("{} has no package {name}", system.name()).into()),
        };
        named.map(package).collect()
    }

    fn makers(&self, system: System) -> impl Iterator<Item = (&str, &str)> {
        let lines = self.makers.lines();
        lines.filter_map(move |line| line.strip_prefix(system.name())?.trim().split_once(' '))
    }

    /// The last line for a package counts: updates come after the release.
    fn map(list: &str) -> BTreeMap<&str, &str> {
        let lines = list.lines().map(str::trim);
        lines.filter_map(|line| line.split_once(' ')).collect()
    }
}

#[cfg(test)]
mod tests;
