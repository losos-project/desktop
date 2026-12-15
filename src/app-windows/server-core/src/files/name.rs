//! Names a host sends, made safe to use in one folder.

use std::path::Path;

/// The name a host gave, as a name in one folder: no folders of its own,
/// not hidden, not empty, and short enough for any file system.
pub(super) fn file_name(given: &str) -> Result<String, String> {
    let name = Path::new(given)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .trim_start_matches('.')
        .trim();
    if name.is_empty() {
        return Err(format!("{given:?} is not a file name"));
    }
    // 255 bytes is the limit almost everywhere; leave room for " (999)".
    let mut end = name.len().min(240);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    Ok(name[..end].to_owned())
}

/// `Name.dmg`, then `Name (2).dmg`, `Name (3).dmg` and on.
pub(super) fn numbered(name: &str, n: u32) -> String {
    if n == 1 {
        return name.to_owned();
    }
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => format!("{stem} ({n}).{extension}"),
        _ => format!("{name} ({n})"),
    }
}
