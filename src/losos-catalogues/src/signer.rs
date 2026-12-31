//! Whose key an APK is signed with. Android checks the signature itself when
//! it installs the file; this reads the certificate, to compare it with what
//! another store says of the same app.

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

use crate::{digest::Digest, error::Error, jar::Jar, scratch::Scratch};

pub struct Signer;

/// Where things are in an APK's end, and what they are called there.
#[repr(u32)]
enum Mark {
    End = 0x0605_4b50,
    /// Version 2 of Android's signatures, which Android 7 and later read.
    Second = 0x7109_871a,
    /// Version 3, which Android 9 and later read.
    Third = 0xf053_68c0,
    /// Version 3.1, which Android 13 and later read.
    ThirdAgain = 0x1b93_ad61,
    /// The longest comment a ZIP file ends with, and its last record.
    Longest = 65_557,
}

impl Signer {
    /// The digest of its certificate.
    pub fn of(apk: &Path) -> Result<Digest, Error> {
        let mut file = File::open(apk).map_err(|e| Error::File(apk.to_owned(), e))?;
        Self::certificate(&mut file).map_or_else(|| Self::oldest(apk), Ok)
    }

    /// The same of an APK that is signed as a JAR alone, which Android still
    /// takes from apps made for Android 10 and older.
    fn oldest(apk: &Path) -> Result<Digest, Error> {
        let scratch = Scratch::new("signer")?;
        let signed = Jar::new(&apk.to_string_lossy(), &scratch).signed();
        // Without a signature there is no such file to read either.
        let signed = signed.map_err(|_| Error::NotSigned)?;
        signed.map(|(_, signer)| signer).ok_or(Error::NotSigned)
    }

    /// The signatures stand before the ZIP file's table of contents, whose
    /// place the file's last record gives.
    pub fn certificate(file: &mut (impl Read + Seek)) -> Option<Digest> {
        let length = file.seek(SeekFrom::End(0)).ok()?;
        let tail = Self::at(file, length.saturating_sub(Mark::Longest as u64), length)?;
        let end = tail
            .windows(4)
            .rposition(|four| four == (Mark::End as u32).to_le_bytes())?;
        let contents = u64::from(Self::four(tail.get(end + 16..)?)?);
        let foot = Self::at(file, contents.checked_sub(24)?, contents)?;
        if &foot[8..] != b"APK Sig Block 42" {
            return None;
        }
        let size = u64::from_le_bytes(*foot.first_chunk()?);
        let block = Self::at(file, contents.checked_sub(size)?, contents - 24)?;
        // Android goes by the newest it knows, so an older one here could
        // name somebody else. All begin alike.
        let entry = [Mark::ThirdAgain, Mark::Third, Mark::Second]
            .into_iter()
            .find_map(|scheme| Self::entry(&block, scheme as u32))?;
        let signers = Self::prefixed(entry)?.0;
        let signed = Self::prefixed(Self::prefixed(signers)?.0)?.0;
        let certificates = Self::prefixed(Self::prefixed(signed)?.1)?.0;
        Some(Digest::of(Self::prefixed(certificates)?.0))
    }

    fn entry(mut block: &[u8], wanted: u32) -> Option<&[u8]> {
        loop {
            let (size, rest) = block.split_first_chunk::<8>()?;
            let size = usize::try_from(u64::from_le_bytes(*size)).ok()?;
            let (entry, after) = rest.split_at_checked(size)?;
            if Self::four(entry)? == wanted {
                return entry.get(4..);
            }
            block = after;
        }
    }

    /// What comes after its own length, and the rest.
    fn prefixed(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
        let size = usize::try_from(Self::four(bytes)?).ok()?;
        bytes.get(4..)?.split_at_checked(size)
    }

    fn four(bytes: &[u8]) -> Option<u32> {
        bytes.first_chunk().map(|four| u32::from_le_bytes(*four))
    }

    fn at(file: &mut (impl Read + Seek), from: u64, to: u64) -> Option<Vec<u8>> {
        // Signatures take kilobytes; a file that says otherwise is broken.
        let size = usize::try_from(to.checked_sub(from)?).ok()?;
        let mut bytes = vec![0; Some(size).filter(|size| *size < 1 << 24)?];
        file.seek(SeekFrom::Start(from)).ok()?;
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }
}
