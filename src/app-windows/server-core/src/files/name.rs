//! Names a host sends, made safe to use in one folder.

use std::path::Path;

/// The name a host gave, as a name in one folder: no folders of its own,
/// not hidden, not empty, and short enough for any file system.
pub(super) fn file_name(given: &str) -> Result<String, String> {
    // Whatever a guest's file system reads as more than a name (a drive,
    // a stream, a folder) is made plain, after the dots that hid the name
    // are gone: `.C:x` is not `C:x`.
    let plain: String = Path::new(given)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = plain
        .trim_start_matches('.')
        .trim()
        .trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return Err(format!("{given:?} is not a file name"));
    }
    let device = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|p| {
            device
                .strip_prefix(p)
                .is_some_and(|n| n.len() == 1 && n != "0")
        });
    let reserved_name = format!("_{name}");
    let name = if reserved {
        reserved_name.as_str()
    } else {
        name
    };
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
