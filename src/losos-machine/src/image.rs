//! The images a machine is made from, read once for their digest.

use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use miette::{IntoDiagnostic, WrapErr, miette};
use sha2::{Digest, Sha256};

use crate::{DiskFormat, Firmware, Name};

/// What a qcow2 header holds that is read here.
struct Qcow2;

impl Qcow2 {
    /// The first four bytes of every qcow2 image.
    const MAGIC: &'static [u8] = b"QFI\xfb";
    /// How much of the header is read: every field below, all big-endian.
    const HEADER: usize = 80;
    /// The bit of version 3's incompatible features for an image whose
    /// contents are in a file of their own.
    const EXTERNAL_DATA: u64 = 1 << 2;

    /// The size of the disk that `header` describes.
    ///
    /// Refuses an image that names another file for libvirt to read. The
    /// name is whatever the image's maker wrote, and libvirt opens it as
    /// root, so the machine could be given any disk or file of this host.
    fn disk_size(header: &[u8]) -> miette::Result<u64> {
        let number = |at: usize| -> miette::Result<u64> {
            let bytes = header.get(at..at + 8).and_then(|b| b.try_into().ok());
            bytes
                .map(u64::from_be_bytes)
                .ok_or_else(|| miette!("its qcow2 header is cut short"))
        };
        // The version shares its eight bytes with the magic before it.
        let version = number(0)? & u64::from(u32::MAX);
        if !matches!(version, 2 | 3) {
            return Err(miette!("it is a qcow2 image of unknown version {version}"));
        }
        let backing_name_at = number(8)?;
        if backing_name_at != 0 || version == 3 && number(72)? & Self::EXTERNAL_DATA != 0 {
            return Err(miette!(
                help = "if you trust where it came from, `qemu-img convert -O qcow2` \
                        makes a copy that is complete by itself",
                "it is not complete: it reads the rest of its disk from another file"
            ));
        }
        number(24)
    }
}

/// The image a machine's disk is a layer over, already on this host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Template {
    pub name: String,
    /// The image's SHA-256, in lowercase hex.
    pub digest: String,
    pub image: PathBuf,
    pub format: DiskFormat,
    /// The image file's length in bytes.
    pub file_size: u64,
    /// The size of the disk the image describes, in bytes.
    pub disk_size: u64,
    pub firmware: Firmware,
}

/// A CD a machine starts with, shared by every machine given the same bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Media {
    pub name: String,
    /// The image's SHA-256, in lowercase hex.
    pub digest: String,
    pub image: PathBuf,
    /// The image file's length in bytes.
    pub file_size: u64,
}

/// An opened image: its file, length and digest.
struct Opened {
    path: PathBuf,
    file_size: u64,
    start: Vec<u8>,
    digest: String,
}

impl Opened {
    /// Open `image` for what `what` is, reading it once for its digest and
    /// keeping its first `keep` bytes.
    fn read(image: &Path, what: &str, keep: usize) -> miette::Result<Self> {
        let path = image
            .canonicalize()
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot find the {what} {}", image.display()))?;
        let reading = || format!("cannot read the {what} {}", path.display());
        let mut file = File::open(&path).into_diagnostic().wrap_err_with(reading)?;
        let file_size = file.metadata().into_diagnostic()?.len();
        let mut start = vec![0; keep];
        let kept = Self::fill(&mut file, &mut start)
            .into_diagnostic()
            .wrap_err_with(reading)?;
        start.truncate(kept);
        let mut hash = Sha256::new();
        hash.update(&start);
        let mut buffer = vec![0; 1 << 20];
        loop {
            let n = file
                .read(&mut buffer)
                .into_diagnostic()
                .wrap_err_with(reading)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        let digest = hash
            .finalize()
            .iter()
            .flat_map(|byte| [byte >> 4, byte & 15])
            .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
            .collect();
        Ok(Self {
            path,
            file_size,
            start,
            digest,
        })
    }

    /// Fill as much of `buffer` as `file` holds, which is less only at its end.
    fn fill(file: &mut File, buffer: &mut [u8]) -> io::Result<usize> {
        let mut filled = 0;
        while filled < buffer.len() {
            match file.read(&mut buffer[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        Ok(filled)
    }
}

impl Template {
    /// The template `image` is, named `name` or, without one, after the file.
    ///
    /// # Errors
    /// The image cannot be read, its header is cut short or names another
    /// file, or no usable name comes out of `name` or the file's name.
    pub fn from_image(
        image: &Path,
        name: Option<&str>,
        firmware: Firmware,
    ) -> miette::Result<Self> {
        // Named before links are followed: a template the system ships is a
        // link into the Nix store, whose file name starts with a store hash.
        let name = name.map_or_else(|| Name::of_image(image), str::to_owned);
        let opened = Opened::read(image, "image", Qcow2::HEADER)?;
        let (format, disk_size) = if opened.start.starts_with(Qcow2::MAGIC) {
            let size = Qcow2::disk_size(&opened.start)
                .wrap_err_with(|| format!("cannot use the image {}", opened.path.display()))?;
            (DiskFormat::Qcow2, size)
        } else {
            (DiskFormat::Raw, opened.file_size)
        };
        Name::check_template(&name)?;
        Ok(Self {
            name,
            digest: opened.digest,
            image: opened.path,
            format,
            file_size: opened.file_size,
            disk_size,
            firmware,
        })
    }
}

impl Media {
    /// The CD `image` is, named after its file as a template is.
    ///
    /// # Errors
    /// The image cannot be read, or its file's name makes no usable name.
    pub fn from_image(image: &Path) -> miette::Result<Self> {
        let name = Name::of_image(image);
        let opened = Opened::read(image, "CD image", 0)?;
        Name::check_template(&name)
            .wrap_err_with(|| format!("rename {} to use it", opened.path.display()))?;
        Ok(Self {
            name,
            digest: opened.digest,
            image: opened.path,
            file_size: opened.file_size,
        })
    }
}
