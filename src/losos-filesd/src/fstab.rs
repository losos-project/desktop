//! A network share as a line of a filesystem table. BusyBox's mount reads
//! its options, the password with them, from a table it is given: on its
//! command line, any process here could read them.

use std::io::{self, Write as _};
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::Path;

use crate::Share;

/// Where `share` is to be mounted.
#[derive(Debug, Clone, Copy)]
pub struct Entry<'a> {
    pub share: &'a Share,
    pub target: &'a str,
}

impl Entry<'_> {
    /// The table's one line.
    pub fn line(&self) -> String {
        let fields = [
            &self.share.source,
            self.target,
            &self.share.fstype,
            &self.share.options(),
        ];
        fields.map(Self::escape).join(" ") + " 0 0\n"
    }

    /// `field` as getmntent(3) reads it back: what separates fields and
    /// lines, and the escape itself, in octal.
    fn escape(field: &str) -> String {
        let mut out = String::with_capacity(field.len());
        for c in field.chars() {
            match c {
                ' ' => out.push_str("\\040"),
                '\t' => out.push_str("\\011"),
                '\n' => out.push_str("\\012"),
                '\\' => out.push_str("\\134"),
                '#' => out.push_str("\\043"),
                _ => out.push(c),
            }
        }
        out
    }
}

/// A file no one but its owner can read at any moment.
#[derive(Debug, Clone, Copy)]
pub struct Private<'a>(pub &'a Path);

impl Private<'_> {
    /// Puts `text` in it: made with that mode, and held to it before anything
    /// is written, as an older file of the name may have had another.
    ///
    /// # Errors
    /// If it cannot be made, given that mode or written.
    pub fn write(&self, text: &str) -> io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(self.0)?;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        file.write_all(text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_one_line_whatever_is_in_it() {
        let share = Share {
            name: "work".into(),
            fstype: "cifs".into(),
            source: "//nas.local/my files".into(),
            user: "me".into(),
            password: "p w\\#".into(),
        };
        let target = "/media/work";
        let line = Entry {
            share: &share,
            target,
        }
        .line();
        assert!(line.starts_with("//nas.local/my\\040files /media/work cifs nosuid,"));
        assert!(line.contains(",password=p\\040w\\134\\043,soft 0 0\n"));
        assert_eq!(line.split_whitespace().count(), 6);
        assert_eq!(line.lines().count(), 1);
    }

    #[test]
    fn a_private_file_is_only_its_owners() {
        let path = std::env::temp_dir().join(format!("losos-filesd-{}", std::process::id()));
        std::fs::write(&path, "older and longer").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        Private(&path).write("secret").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "secret");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        std::fs::remove_file(&path).unwrap();
    }
}
