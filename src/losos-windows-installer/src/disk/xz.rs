//! Decompressing a release's `.raw.xz` straight into a partition.
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use miette::{IntoDiagnostic, Result, WrapErr, bail};

use super::{AlignedBuf, Device};

/// Counts what a reader has handed out, for progress.
struct Counted<R> {
    inner: R,
    count: u64,
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.count += n as u64;
        Ok(n)
    }
}

/// Decompresses the `.raw.xz` at `path` into the `capacity` bytes at `start`
/// and returns how many it wrote. `progress` gets compressed bytes: read, all.
///
/// # Errors
/// When the file is damaged or larger than the partition, or the disk fails.
pub fn write_xz(
    device: &mut Device,
    start: u64,
    capacity: u64,
    path: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<u64> {
    let file = File::open(path)
        .into_diagnostic()
        .wrap_err_with(|| path.display().to_string())?;
    let total = file.metadata().into_diagnostic()?.len();
    let mut input = Counted {
        inner: io::BufReader::with_capacity(1 << 20, file),
        count: 0,
    };
    // Every release file is xz's default multi-block form (image.nix runs
    // xz --threads), so liblzma can decode its blocks in parallel.
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX));
    let stream = liblzma::stream::MtStreamBuilder::new()
        .threads(threads)
        // Threads only while their buffers fit in 1 GiB; past that liblzma
        // decodes on one thread rather than stopping.
        .memlimit_threading(1 << 30)
        .memlimit_stop(u64::MAX)
        .decoder()
        .into_diagnostic()?;
    let mut decoder = liblzma::read::XzDecoder::new_stream(&mut input, stream);

    let sector = usize::try_from(device.sector_size()).into_diagnostic()?;
    let chunk = 4 << 20;
    let mut buffer = AlignedBuf::new(chunk);
    let mut written = 0u64;
    loop {
        // Fill the whole chunk, so every write but the last is a whole number
        // of sectors.
        let mut filled = 0;
        while filled < chunk {
            let n = decoder
                .read(&mut buffer[filled..])
                .into_diagnostic()
                .wrap_err_with(|| format!("decompressing {}", path.display()))?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled == 0 {
            break;
        }
        let padded = filled.div_ceil(sector) * sector;
        buffer[filled..padded].fill(0);
        if written + padded as u64 > capacity {
            bail!(
                "{} does not fit its {} byte partition",
                path.display(),
                capacity
            );
        }
        device
            .write_at(start + written, &buffer[..padded])
            .into_diagnostic()
            .wrap_err("writing to the disk")?;
        written += padded as u64;
        progress(decoder.get_ref().count, total);
        if filled < chunk {
            break;
        }
    }
    device.flush().into_diagnostic()?;
    Ok(written)
}
