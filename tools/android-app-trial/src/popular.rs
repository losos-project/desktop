//! Which apps people download most, as F-Droid and `IzzyOnDroid` count them
//! in public. Neither says who downloaded what.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

use serde::Deserialize;

use crate::Failure;

/// A week of one of F-Droid's servers.
#[derive(Deserialize)]
struct Week {
    paths: HashMap<String, Hits>,
}

#[derive(Deserialize)]
struct Hits {
    hits: u64,
}

/// Each store's apps, the most downloaded first.
pub struct Popular {
    stores: Vec<Vec<String>>,
}

impl Popular {
    /// From `counts`, which has F-Droid's weeks in `fdroid/` and
    /// `IzzyOnDroid`'s in `izzy.json`, for the apps that are in `lists`, the
    /// folder losos-catalogues writes.
    pub fn read(counts: &Path, lists: &Path) -> Result<Self, Failure> {
        let mut fdroid: BTreeMap<String, u64> = BTreeMap::new();
        for week in fs::read_dir(counts.join("fdroid"))? {
            let week: Week = serde_json::from_slice(&fs::read(week?.path())?)?;
            for (path, count) in week.paths {
                if let Some(package) = Self::package(&path) {
                    *fdroid.entry(package.to_owned()).or_default() += count.hits;
                }
            }
        }
        let izzy = serde_json::from_slice(&fs::read(counts.join("izzy.json"))?)?;
        Ok(Self {
            stores: vec![
                Self::ranked("fdroid", &fdroid, &Self::listed(lists, "fdroid")?),
                Self::ranked("izzy", &izzy, &Self::listed(lists, "izzy")?),
            ],
        })
    }

    /// `/repo/org.example_12.apk` is version code 12 of org.example.
    fn package(path: &str) -> Option<&str> {
        let name = path.strip_prefix("/repo/")?.strip_suffix(".apk")?;
        let (package, code) = name.rsplit_once('_')?;
        code.bytes().all(|b| b.is_ascii_digit()).then_some(package)
    }

    /// The apps a store has a version of for the Pixel.
    fn listed(lists: &Path, source: &str) -> Result<HashSet<String>, Failure> {
        let path = lists.join(source).join("installers.json");
        let apps: HashMap<String, serde_json::Value> = serde_json::from_slice(&fs::read(path)?)?;
        Ok(apps.into_keys().collect())
    }

    fn ranked(
        source: &str,
        counts: &BTreeMap<String, u64>,
        listed: &HashSet<String>,
    ) -> Vec<String> {
        let mut apps: Vec<(&String, &u64)> = counts
            .iter()
            .filter(|(package, _)| listed.contains(*package))
            .collect();
        apps.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
        let ids = apps.into_iter();
        ids.map(|(package, _)| format!("{source}/{package}"))
            .collect()
    }

    /// `others`, then the first of each store in turn until there are
    /// `count`. An app that two stores have is taken once.
    pub fn first(&self, count: usize, others: &[&str]) -> Vec<String> {
        let mut apps: Vec<String> = others.iter().map(|app| (*app).to_owned()).collect();
        let mut packages = HashSet::new();
        let most = self.stores.iter().map(Vec::len).max().unwrap_or(0);
        for place in 0..most {
            for app in self.stores.iter().filter_map(|store| store.get(place)) {
                let package = app.split_once('/').map_or("", |(_, package)| package);
                if apps.len() < count && packages.insert(package) {
                    apps.push(app.clone());
                }
            }
        }
        apps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_names_its_app() {
        let package = Popular::package("/repo/org.a_b.c_1022.apk");
        assert_eq!(package, Some("org.a_b.c"));
        for other in ["/F-Droid.apk", "/repo/index-v2.json", "/repo/a_b.apk"] {
            assert_eq!(Popular::package(other), None);
        }
    }

    #[test]
    fn the_stores_take_turns_and_an_app_is_taken_once() {
        let counts = |apps: &[(&str, u64)]| -> BTreeMap<String, u64> {
            apps.iter().map(|(id, n)| ((*id).to_owned(), *n)).collect()
        };
        let listed = ["a", "b", "c"].map(str::to_owned).into();
        let popular = Popular {
            stores: vec![
                Popular::ranked("fdroid", &counts(&[("a", 1), ("b", 9), ("x", 99)]), &listed),
                Popular::ranked("izzy", &counts(&[("b", 9), ("c", 1)]), &listed),
            ],
        };
        let apps = popular.first(4, &["play/z"]);
        assert_eq!(apps, ["play/z", "fdroid/b", "fdroid/a", "izzy/c"]);
        assert_eq!(popular.first(2, &["play/z"]).len(), 2);
    }
}
