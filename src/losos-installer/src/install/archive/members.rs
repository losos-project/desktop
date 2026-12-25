//! What the initial update archive may hold, checked before it is unpacked.
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::Sender;

use crate::github;
use crate::install::verify::MANIFEST;
use crate::install::{Event, command};

/// Verify that the archive contains exactly the regular-file members
/// expected from the signed manifest and transfer names before letting
/// tar extract anything. All members are flat file names, not paths.
pub(super) fn check_members(
    archive_text: &str,
    wanted: &BTreeMap<String, github::File>,
    events: &Sender<Event>,
) -> Result<(), String> {
    let listing = command(
        "bash",
        &[
            "-o",
            "pipefail",
            "-c",
            r#"xz -dc -- "$1" | tar -tvf -"#,
            "losos-initial-update",
            archive_text,
        ],
        true,
        events,
    )?;
    let mut actual_members = Vec::new();
    for line in listing.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line.split_whitespace();
        let kind = fields.next().unwrap_or_default();
        let member = fields.last().unwrap_or_default();
        let path = Path::new(member);
        if !kind.starts_with('-')
            || path.components().count() != 1
            || path.file_name().and_then(|name| name.to_str()) != Some(member)
        {
            return Err(format!("unsafe initial update archive member: {line}"));
        }
        actual_members.push(member.to_owned());
    }
    actual_members.sort();
    if actual_members.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("initial update archive contains duplicate members".to_owned());
    }
    let mut expected_members = vec!["SHA256SUMS".to_owned(), "SHA256SUMS.gpg".to_owned()];
    for name in wanted.keys() {
        if MANIFEST.contains(&name.as_str()) {
            continue;
        }
        expected_members.push(if name.ends_with(".raw.xz") {
            name.clone()
        } else {
            format!("{name}.xz")
        });
    }
    expected_members.sort();
    if actual_members != expected_members {
        return Err(format!(
            "initial update archive members differ from the transfer set (expected {}, got {})",
            expected_members.len(),
            actual_members.len()
        ));
    }
    Ok(())
}
