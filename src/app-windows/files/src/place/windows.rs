//! Windows' paths: `C:\Users\me` is `/C:/Users/me`, and `/` has the drives.

use std::path::{Path, PathBuf};

use super::{Paths, Place};
use crate::status::Status;

#[derive(Clone, Copy, Debug)]
pub struct Here;

impl Paths for Here {
    fn home() -> Vec<u8> {
        let home = std::env::var_os("USERPROFILE").unwrap_or_else(|| r"C:\".into());
        Self::text(Path::new(&home))
    }

    fn place(parts: &[&[u8]]) -> Result<Place, Status> {
        let Some((drive, rest)) = parts.split_first() else {
            return Ok(Place(PathBuf::new()));
        };
        let [letter @ (b'a'..=b'z' | b'A'..=b'Z'), b':'] = drive else {
            return Err(Status::NoSuchFile);
        };
        let mut path = PathBuf::from(format!("{}:\\", char::from(*letter)));
        for part in rest {
            let name = str::from_utf8(part).map_err(|_| Status::NoSuchFile)?;
            // A colon would name another stream of the file, and a
            // backslash a file further down.
            if name.contains([':', '\\']) {
                return Err(Status::NoSuchFile);
            }
            path.push(name);
        }
        Ok(Place(path))
    }

    fn text(path: &Path) -> Vec<u8> {
        let text = path.to_string_lossy();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        let text = text.replace('\\', "/");
        let rooted = text.as_bytes().get(1) == Some(&b':');
        let text = if rooted { format!("/{text}") } else { text };
        text.into_bytes()
    }

    /// Without the letters of floppy disks, which are slow to answer.
    fn drives() -> Vec<PathBuf> {
        let all = ('C'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\")));
        all.filter(|drive| drive.exists()).collect()
    }

    fn link(_: &[u8], _: &Path) -> Result<(), Status> {
        Err(Status::Unsupported)
    }
}
