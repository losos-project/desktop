//! Which files of a release an install reads: what the transfers' patterns
//! match, of one version.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::github::File;
use crate::signature::SIGNATURE;

/// The `MatchPattern=` of every transfer's `[Source]` in `templates`, the
/// names sysupdate will ask the mirror for.
///
/// # Errors
/// When a transfer cannot be read, or none names a source.
pub fn source_patterns(templates: &Path) -> Result<Vec<String>, String> {
    let fail = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let mut paths: Vec<PathBuf> = fs::read_dir(templates)
        .map_err(|e| fail(templates, e))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "transfer"))
        .collect();
    paths.sort();
    let mut patterns = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(|e| fail(&path, e))?;
        let mut source = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                source = line == "[Source]";
            } else if let Some(value) = line.strip_prefix("MatchPattern=").filter(|_| source) {
                // Several patterns are separated by spaces.
                patterns.extend(value.split_whitespace().map(str::to_owned));
            }
        }
    }
    if patterns.is_empty() {
        return Err(format!(
            "{}: no transfer names a source",
            templates.display()
        ));
    }
    Ok(patterns)
}

/// What `@v` stands for when `name` matches the sysupdate `pattern`, or
/// `None` when it does not match. `@v` is a version, `@@` a literal `@`,
/// and any other `@` field matches anything; a pattern without `@v`
/// matches with an empty version.
#[must_use]
pub fn version_of(pattern: &str, name: &str) -> Option<String> {
    fn walk(pattern: &[u8], name: &[u8], version: &mut Option<String>) -> bool {
        match pattern {
            [] => name.is_empty(),
            [b'@', b'@', rest @ ..] => {
                name.first() == Some(&b'@') && walk(rest, &name[1..], version)
            }
            [b'@', field, rest @ ..] => {
                // sysupdate's version characters; '_' separates fields in
                // every name the OS writes, so it ends a version.
                let allowed =
                    |b: &u8| *field != b'v' || b.is_ascii_alphanumeric() || b".+~^-".contains(b);
                let longest = name.iter().take_while(|b| allowed(b)).count();
                (1..=longest).rev().any(|end| {
                    let mut inner = version.clone();
                    if *field == b'v' {
                        let text = String::from_utf8_lossy(&name[..end]).into_owned();
                        if version.as_ref().is_some_and(|v| *v != text) {
                            return false;
                        }
                        inner = Some(text);
                    }
                    walk(rest, &name[end..], &mut inner) && {
                        *version = inner;
                        true
                    }
                })
            }
            [c, rest @ ..] => name.first() == Some(c) && walk(rest, &name[1..], version),
        }
    }
    let mut version = None;
    walk(pattern.as_bytes(), name.as_bytes(), &mut version).then(|| version.unwrap_or_default())
}

/// The files of `files` an install reads: the manifest, its signatures and
/// each transfer's file of `version`, or of the newest one with them all.
///
/// # Errors
/// When the manifest, its signature or a transfer's file is missing.
pub fn wanted(
    files: &BTreeMap<String, File>,
    patterns: &[String],
    version: Option<&str>,
) -> Result<BTreeMap<String, File>, String> {
    let per_pattern: Vec<Vec<(String, &String)>> = patterns
        .iter()
        .map(|pattern| {
            files
                .keys()
                .filter_map(|name| Some((version_of(pattern, name)?, name)))
                .collect()
        })
        .collect();
    let complete = |v: &str| {
        per_pattern
            .iter()
            .all(|found| found.iter().any(|(fv, _)| fv == v))
    };
    // CI's versions are `<YYYYMMDD>.<HHMMSS>`, all the same width, so the
    // newest is the greatest as text.
    let chosen = match version {
        Some(v) => complete(v).then(|| v.to_owned()),
        None => per_pattern
            .iter()
            .flatten()
            .map(|(v, _)| v)
            .filter(|v| complete(v))
            .max()
            .cloned(),
    }
    .ok_or_else(|| match version {
        Some(v) => format!("the release has no full set of files for {v}"),
        None => "the channel has no version with every file the transfers need".to_owned(),
    })?;

    let mut picked = BTreeMap::new();
    for name in ["SHA256SUMS", "SHA256SUMS.gpg"] {
        let file = files
            .get(name)
            .ok_or_else(|| format!("the release has no {name}"))?;
        picked.insert(name.to_owned(), file.clone());
    }
    let signature = files.get_key_value(SIGNATURE);
    picked.extend(signature.map(|(name, file)| (name.clone(), file.clone())));
    for (v, name) in per_pattern.iter().flatten() {
        if *v == chosen {
            picked.insert((*name).clone(), files[*name].clone());
        }
    }
    Ok(picked)
}
