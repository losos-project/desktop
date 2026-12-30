//! Which app is opened in which of CI's jobs.

use serde::Serialize;

use crate::Failure;

/// A job of the matrix.
#[derive(Debug, Serialize)]
struct Job {
    number: usize,
    apps: String,
}

pub struct Plan;

impl Plan {
    /// The matrix. Each job takes every so-manieth app, so that none has all
    /// the large ones.
    pub fn divide(apps: &[String], jobs: usize) -> Result<String, Failure> {
        let jobs = jobs.clamp(1, apps.len().max(1));
        let matrix: Vec<Job> = (0..jobs)
            .map(|first| {
                let apps = apps.iter().skip(first).step_by(jobs);
                let apps: Vec<&str> = apps.map(String::as_str).collect();
                Job {
                    number: first + 1,
                    apps: apps.join(" "),
                }
            })
            .filter(|job| !job.apps.is_empty())
            .collect();
        if matrix.is_empty() {
            return Err("there are no apps".into());
        }
        Ok(serde_json::json!({ "include": matrix }).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_app_is_in_one_job() {
        let apps = ["a", "b", "c"].map(str::to_owned);
        let matrix = Plan::divide(&apps, 2).unwrap();
        assert_eq!(
            matrix,
            r#"{"include":[{"apps":"a c","number":1},{"apps":"b","number":2}]}"#
        );
        assert!(Plan::divide(&[], 3).is_err());
    }
}
