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
mod tests;
