//! A computer that is a list of files, for the check.

use derisk_files::{Answer, Machine, Refusal};
use losos_plugin::fs::{Kind, Metadata};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Flatpak's files and the image's, and who may change them.
pub struct Computer {
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    /// Who owns a directory and its rights, where that is not root's 0o755.
    odd: BTreeMap<String, (Kind, u32, u32)>,
}

impl Machine for Computer {
    fn read(&self, path: &str) -> Result<Vec<u8>, Refusal> {
        let files = self.files.borrow();
        files
            .get(path)
            .cloned()
            .ok_or_else(|| Refusal::Missing(path.to_owned()))
    }

    fn look_at(&self, path: &str) -> Result<Metadata, Refusal> {
        let (kind, uid, mode) = self.odd.get(path).copied().unwrap_or((Kind::Dir, 0, 0o755));
        Ok(Metadata {
            kind,
            size: 0,
            mode,
            uid,
            gid: 0,
            modified: 0,
        })
    }

    fn write(&self, path: &str, text: &str) -> Result<(), Refusal> {
        self.files.borrow_mut().insert(path.to_owned(), text.into());
        Ok(())
    }

    fn remove(&self, path: &str) -> Result<(), Refusal> {
        self.files.borrow_mut().remove(path);
        Ok(())
    }
}

impl Computer {
    /// The app, as Flatpak names it.
    pub fn app() -> &'static str {
        "app/org.derisk.Shell/x86_64/stable"
    }

    /// The image's key, in its packet.
    pub fn key() -> [u8; 4] {
        [0x98, 2, 1, 2]
    }

    pub fn commit() -> String {
        "0123456789abcdef".repeat(4)
    }

    pub fn deployment() -> String {
        format!("/flatpak/{}/{}", Computer::app(), Computer::commit())
    }

    /// Where Flatpak has the commit that it took from the remote.
    pub fn installed() -> String {
        format!("/flatpak/repo/refs/remotes/losos/{}", Computer::app())
    }

    /// Everything as it should be, and an answer from before.
    pub fn good() -> Computer {
        let commit = Computer::commit();
        let deployment = Computer::deployment();
        let files = [
            ("/answer".to_owned(), b"/old\n".to_vec()),
            ("/key".to_owned(), Computer::key().to_vec()),
            ("/image/share/derisk/built".to_owned(), b"100\n".to_vec()),
            (
                "/flatpak/repo/config".to_owned(),
                b"[remote \"losos\"]\n".to_vec(),
            ),
            (
                "/flatpak/repo/losos.trustedkeys.gpg".to_owned(),
                [&Computer::key()[..], &[0xb0, 1, 0]].concat(),
            ),
            (Computer::installed(), format!("{commit}\n").into_bytes()),
            (
                format!("{deployment}/deploy"),
                format!("losos\0{commit}\0\0\0rest").into_bytes(),
            ),
            (
                format!("{deployment}/files/share/derisk/built"),
                b"100\n".to_vec(),
            ),
        ];
        Computer {
            files: RefCell::new(files.into()),
            odd: BTreeMap::new(),
        }
    }

    pub fn with(self, path: &str, bytes: impl Into<Vec<u8>>) -> Computer {
        self.files
            .borrow_mut()
            .insert(path.to_owned(), bytes.into());
        self
    }

    pub fn without(self, path: &str) -> Computer {
        self.files.borrow_mut().remove(path);
        self
    }

    pub fn odd(mut self, path: &str, kind: Kind, uid: u32, mode: u32) -> Computer {
        self.odd.insert(path.to_owned(), (kind, uid, mode));
        self
    }

    pub fn answer(&self) -> Result<String, Refusal> {
        let answer = Answer::from_settings(|name| {
            let value = match name {
                "answer" => "/answer",
                "installation" => "/flatpak",
                "remote" => "losos",
                "app" => Computer::app(),
                "key" => "/key",
                "image" => "/image",
                _ => return None,
            };
            Some(value.to_owned())
        });
        let found = answer.found(self);
        let written = self.read("/answer").ok();
        assert_eq!(
            written,
            found
                .as_ref()
                .ok()
                .map(|files| format!("{files}\n").into_bytes()),
            "the file says what was found, and is gone if nothing was"
        );
        found
    }
}
