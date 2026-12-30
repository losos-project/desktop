//! Which app is opened in which of CI's jobs.

use std::{fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::Failure;

/// What Flathub's `/api/v2/collection/popular` says of an app.
#[derive(Deserialize)]
struct Hit {
    app_id: String,
    arches: Vec<String>,
    runtime: String,
}

#[derive(Deserialize)]
struct Popular {
    hits: Vec<Hit>,
}

/// A job of the matrix.
#[derive(Debug, Serialize)]
struct Job {
    number: usize,
    apps: String,
}

pub struct Plan;

impl Plan {
    /// Prints the matrix. Apps on one runtime stay together, since each job
    /// downloads the runtimes of its apps.
    pub fn divide(popular: &Path, count: usize, jobs: usize) -> Result<(), Failure> {
        let popular: Popular = serde_json::from_slice(&fs::read(popular)?)?;
        let jobs = Self::jobs(popular, count, jobs);
        if jobs.is_empty() {
            return Err("there are no apps".into());
        }
        println!("{}", serde_json::json!({ "include": jobs }));
        Ok(())
    }

    fn jobs(popular: Popular, count: usize, jobs: usize) -> Vec<Job> {
        let hits = popular.hits.into_iter();
        let mut hits: Vec<Hit> = hits
            .filter(|hit| hit.arches.iter().any(|arch| arch == "x86_64"))
            .take(count)
            .collect();
        hits.sort_by(|a, b| a.runtime.cmp(&b.runtime));
        let each = hits.len().div_ceil(jobs.max(1)).max(1);
        hits.chunks(each)
            .enumerate()
            .map(|(number, hits)| {
                let ids: Vec<&str> = hits.iter().map(|hit| hit.app_id.as_str()).collect();
                Job {
                    number: number + 1,
                    apps: ids.join(" "),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_on_one_runtime_share_a_job() {
        let hit = |id: &str, arch: &str, runtime: &str| Hit {
            app_id: id.to_owned(),
            arches: vec![arch.to_owned()],
            runtime: runtime.to_owned(),
        };
        let hits = vec![
            hit("a", "x86_64", "gnome"),
            hit("b", "x86_64", "kde"),
            hit("arm", "aarch64", "gnome"),
            hit("c", "x86_64", "gnome"),
            hit("d", "x86_64", "gnome"),
        ];
        let jobs = Plan::jobs(Popular { hits }, 3, 2);
        let apps: Vec<&str> = jobs.iter().map(|job| job.apps.as_str()).collect();
        assert_eq!(apps, ["a c", "b"]);
    }
}
