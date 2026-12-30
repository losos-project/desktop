//! An app's list of versions, newest first, packed as Microsoft's MSZIP.

use miniz_oxide::inflate::{
    TINFLStatus,
    core::{
        DecompressorOxide, decompress, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
    },
};
use serde::Deserialize;

use crate::error::Error;

#[derive(Deserialize)]
pub struct Versions {
    #[serde(rename = "vD")]
    versions: Vec<Version>,
}

#[derive(Deserialize)]
pub struct Version {
    /// Where its manifest is, below the same address.
    #[serde(rename = "rP")]
    path: String,
    #[serde(rename = "s256H")]
    sha256: String,
}

/// The sizes MSZIP is made of.
enum Size {
    /// What is before the first block.
    Header = 24,
    /// The packed length in front of each block.
    Length = 4,
    /// The most text a block holds.
    Block = 1 << 15,
    /// Far more than any list of versions.
    Most = 1 << 25,
}

impl Version {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

impl Versions {
    pub fn newest(packed: &[u8]) -> Result<Version, Error> {
        let text = Self::unpacked(packed)?;
        let read: Self = serde_saphyr::from_slice(&text)
            .map_err(|e| Error::Unexpected("winget", e.to_string()))?;
        let newest = read.versions.into_iter().next();
        newest
            .filter(|version| !version.path.contains("..") && !version.path.contains("://"))
            .ok_or_else(|| Error::Unexpected("winget", "no versions".into()))
    }

    /// Every block's text can point back into the blocks before it, so they
    /// all go into one buffer.
    pub fn unpacked(packed: &[u8]) -> Result<Vec<u8>, Error> {
        let wrong = |why: &str| Error::Unexpected("winget", why.to_owned());
        let mut text = Vec::new();
        let mut rest = packed
            .get(Size::Header as usize..)
            .ok_or_else(|| wrong("a list of versions that is cut off"))?;
        while !rest.is_empty() {
            let (length, after) = rest
                .split_first_chunk::<{ Size::Length as usize }>()
                .ok_or_else(|| wrong("a block without a length"))?;
            let length = u32::from_le_bytes(*length) as usize;
            let block = after
                .get(..length)
                .ok_or_else(|| wrong("a block that is cut off"))?;
            let deflated = block
                .strip_prefix(b"CK")
                .ok_or_else(|| wrong("a block that is not MSZIP"))?;
            let start = text.len();
            if start > Size::Most as usize {
                return Err(wrong("a list of versions that is too long"));
            }
            text.resize(start + Size::Block as usize, 0);
            let (status, _, written) = decompress(
                &mut DecompressorOxide::new(),
                deflated,
                &mut text,
                start,
                TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
            );
            if status != TINFLStatus::Done {
                return Err(wrong("a block that does not unpack"));
            }
            text.truncate(start + written);
            rest = &after[length..];
        }
        Ok(text)
    }
}
