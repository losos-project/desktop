//! What may name a machine, a template or a CD.

use std::path::Path;

use miette::miette;

/// A name that is checked before it ends up in a volume's file name, a
/// window's title or a Wayland security context.
pub struct Name;

impl Name {
    /// Check `name` can name a machine: 1-32 characters of a-z, 0-9 and `-`,
    /// starting with a letter.
    ///
    /// # Errors
    /// When it cannot.
    pub fn check_machine(name: &str) -> miette::Result<()> {
        let usable = (1..=32).contains(&name.len())
            && name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if usable {
            Ok(())
        } else {
            Err(miette!(
                "`{name}` cannot name a machine: 1-32 characters of a-z, 0-9 and `-`, \
                 starting with a letter"
            ))
        }
    }

    /// Check `name` can name a template or a CD.
    ///
    /// # Errors
    /// When it cannot.
    pub fn check_template(name: &str) -> miette::Result<()> {
        let usable = (1..=64).contains(&name.len())
            && !name.starts_with(['.', '-'])
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b));
        if usable {
            Ok(())
        } else {
            Err(miette!(
                help = "name it with --template-name",
                "`{name}` cannot name a template: 1-64 characters of a-z, 0-9, `.`, `_` \
                 and `-`, not starting with `.` or `-`"
            ))
        }
    }

    /// A name made from an image's file name: lowercase, the usual disk
    /// extensions dropped, anything else a name cannot hold turned into `-`.
    #[must_use]
    pub fn of_image(image: &Path) -> String {
        let file = image
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let stem = [".qcow2", ".raw", ".img", ".iso"]
            .into_iter()
            .find_map(|extension| file.strip_suffix(extension))
            .unwrap_or(&file);
        stem.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '-'
                }
            })
            .take(64)
            .collect()
    }
}
