//! Uploading a large file in chunks.

use std::{fs, io::Read, path::Path};

use super::Cloud;
use crate::{encode_segment, Error};

/// The size of each chunk; Nextcloud wants at least 5 MiB but for the last.
pub const CHUNK: u64 = 64 << 20;

impl Cloud<'_> {
    /// Nextcloud's chunked upload, version 2: a folder under `uploads`
    /// naming where the file goes, the chunks numbered from 1, then a MOVE
    /// of its `.file` there, which assembles them.
    pub(super) fn put_chunked(
        &self,
        rel: &str,
        path: &Path,
        size: u64,
        mtime: i64,
    ) -> Result<(), Error> {
        let destination = self.url(rel);
        let id = format!("losos-backup-{:016x}-{}", crate::now(), fnv(rel));
        let uploads = format!(
            "{}/remote.php/dav/uploads/{}/{id}",
            self.base,
            encode_segment(&self.user)
        );
        self.request("MKCOL", &uploads)
            .set("Destination", &destination)
            .call()?;
        let result = (|| -> Result<(), Error> {
            let mut file = fs::File::open(path)?;
            let mut sent = 0;
            let mut number = 1;
            while sent < size {
                let len = CHUNK.min(size - sent);
                self.request("PUT", &format!("{uploads}/{number:05}"))
                    .set("Destination", &destination)
                    .set("OC-Total-Length", &size.to_string())
                    .set("Content-Length", &len.to_string())
                    .send((&mut file).take(len))?;
                sent += len;
                number += 1;
            }
            self.request("MOVE", &format!("{uploads}/.file"))
                .set("Destination", &destination)
                .set("OC-Total-Length", &size.to_string())
                .set("X-OC-MTime", &mtime.to_string())
                .set("Overwrite", "T")
                .call()?;
            Ok(())
        })();
        if result.is_err() {
            let _ = self.request("DELETE", &uploads).call();
        }
        result
    }
}

/// FNV-1a of `s`, which with the time makes an upload's folder name
/// unique enough.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}
