//! Uploading a repository's Git LFS objects through LFS's batch API.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

use serde_json::{json, Value};

use super::Forge;
use crate::{cloud::basic, scratch::Scratch, Error};

mod store;

use store::lfs_objects;

/// The media type of Git LFS's API.
const LFS_TYPE: &str = "application/vnd.git-lfs+json";

/// Objects asked about in one batch request.
const LFS_BATCH: usize = 100;

impl Forge<'_> {
    /// Uploads the Git LFS objects of a repository that the box lacks, through
    /// LFS's batch API on `url`, so a repository using LFS is whole on the
    /// box rather than pointers to files only this computer has. With the
    /// pinned agent rather than git-lfs, which would resolve the box's name
    /// itself and trust the system's CAs instead of the box's certificate.
    /// Every object in the local store goes up, those of other branches
    /// too; the box answers for those it has without an upload.
    pub(super) fn push_lfs(&self, scratch: &Scratch, url: &str) -> Result<(), Error> {
        let mut objects = Vec::new();
        for store in scratch.lfs_stores() {
            objects.extend(lfs_objects(&store)?);
        }
        // The same object in both is asked about once.
        objects.sort();
        objects.dedup_by(|a, b| a.0 == b.0);
        if objects.is_empty() {
            return Ok(());
        }
        let auth = basic(&self.user, &self.token);
        let batch = format!("{url}/info/lfs/objects/batch");
        for chunk in objects.chunks(LFS_BATCH) {
            let request: Vec<Value> = chunk
                .iter()
                .map(|(oid, size, _)| json!({ "oid": oid, "size": size }))
                .collect();
            let answer: Value = match self
                .agent
                .post(&batch)
                .set("Authorization", &auth)
                .set("Accept", LFS_TYPE)
                .set("Content-Type", LFS_TYPE)
                .send_json(json!({
                    "operation": "upload",
                    "transfers": ["basic"],
                    "objects": request,
                })) {
                // LosOS Repos keeps no LFS objects: its pages answer there.
                Ok(answer) => answer.into_json().map_err(|_| Self::no_lfs())?,
                Err(ureq::Error::Status(404 | 405 | 501, _)) => return Err(Self::no_lfs()),
                Err(e) => return Err(e.into()),
            };
            let responses = match_lfs_objects(&answer, chunk)?;
            for (oid, size, path) in chunk {
                let object = responses
                    .get(oid.as_str())
                    .expect("validated LFS response contains every requested object");
                if let Some(error) = object["error"]["message"].as_str() {
                    return Err(Error::new(format!("Git LFS object {oid}: {error}")));
                }
                let Some(upload) = object["actions"].get("upload") else {
                    continue;
                };
                let mut put = self.agent.put(upload["href"].as_str().unwrap_or_default());
                for (name, value) in upload["header"].as_object().into_iter().flatten() {
                    put = put.set(name, value.as_str().unwrap_or_default());
                }
                put.set("Content-Type", "application/octet-stream")
                    .set("Content-Length", &size.to_string())
                    .send(fs::File::open(path)?)?;
                if let Some(verify) = object["actions"].get("verify") {
                    let mut post = self.agent.post(verify["href"].as_str().unwrap_or_default());
                    for (name, value) in verify["header"].as_object().into_iter().flatten() {
                        post = post.set(name, value.as_str().unwrap_or_default());
                    }
                    post.set("Accept", LFS_TYPE)
                        .set("Content-Type", LFS_TYPE)
                        .send_json(json!({ "oid": oid, "size": size }))?;
                }
            }
        }
        Ok(())
    }

    /// What the report says of a box without an LFS endpoint.
    fn no_lfs() -> Error {
        Error::new("its Git LFS files were not pushed: LosOS Repos does not take them")
    }
}

fn match_lfs_objects<'a>(
    answer: &'a Value,
    requested: &[(String, u64, std::path::PathBuf)],
) -> Result<BTreeMap<&'a str, &'a Value>, Error> {
    let Some(objects) = answer["objects"].as_array() else {
        return Err(Error::new("Git LFS returned no objects for its batch"));
    };
    if objects.len() != requested.len() {
        return Err(Error::new("Git LFS returned an incomplete object batch"));
    }

    let requested_oids: BTreeSet<&str> = requested.iter().map(|(oid, _, _)| oid.as_str()).collect();
    let mut matched = BTreeMap::new();
    for object in objects {
        let Some(oid) = object["oid"].as_str() else {
            return Err(Error::new("Git LFS returned an object without an OID"));
        };
        if !requested_oids.contains(oid) {
            return Err(Error::new(format!(
                "Git LFS returned unexpected object {oid}"
            )));
        }
        if matched.insert(oid, object).is_some() {
            return Err(Error::new(format!(
                "Git LFS returned object {oid} more than once"
            )));
        }
    }

    for (oid, size, _) in requested {
        let Some(object) = matched.get(oid.as_str()) else {
            return Err(Error::new(format!("Git LFS did not return object {oid}")));
        };
        if object["size"].as_u64() != Some(*size) {
            return Err(Error::new(format!(
                "Git LFS returned the wrong size for object {oid}"
            )));
        }
    }
    Ok(matched)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_lfs_batch_objects_by_oid_and_rejects_invalid_batches() {
        let requested = vec![
            ("a".to_owned(), 3, "a".into()),
            ("b".to_owned(), 5, "b".into()),
        ];
        let answer = json!({
            "objects": [
                {"oid": "b", "size": 5},
                {"oid": "a", "size": 3},
            ]
        });
        let matched = match_lfs_objects(&answer, &requested).unwrap();
        assert_eq!(matched["a"]["size"], 3);
        assert_eq!(matched["b"]["size"], 5);

        for objects in [
            json!([{"oid": "a", "size": 3}]),
            json!([{"oid": "a", "size": 3}, {"oid": "a", "size": 3}]),
            json!([{"oid": "a", "size": 3}, {"oid": "c", "size": 5}]),
            json!([{"oid": "a", "size": 3}, {"oid": "b", "size": 4}]),
        ] {
            assert!(match_lfs_objects(&json!({"objects": objects}), &requested).is_err());
        }
        assert!(match_lfs_objects(&json!({}), &requested).is_err());
    }
}
