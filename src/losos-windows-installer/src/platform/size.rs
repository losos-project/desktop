//! How much of the disk LosOS gets.
use losos_windows_installer::config;
use losos_windows_installer::layout::{GIB, Region, required, size_text};
use losos_windows_installer::windows as win;
use miette::{Result, bail, miette};

use crate::ask;
use crate::options::Options;

/// Free space Windows keeps on C: whatever is asked for: below this,
/// Windows Update stops installing.
const KEEP_FREE: u64 = 10 * GIB;

/// The size asked for, on the command line or here, if it is between what
/// LosOS needs and what C: and the free space `behind` it can give up.
pub(super) fn choose_size(
    o: &Options,
    machine: &win::Machine,
    drive: &str,
    c_size: u64,
    behind: &Region,
) -> Result<u64> {
    let (size_min, _) = win::supported_size(drive)?;
    let used = c_size.saturating_sub(win::free_space(std::path::Path::new(&format!(
        "{drive}\\"
    )))?);
    let floor = size_min.max(used + KEEP_FREE);
    let most = c_size.saturating_sub(floor) / GIB * GIB + behind.len() / GIB * GIB;
    let least = required(config::USR_SIZE, machine.ram).div_ceil(GIB) * GIB;
    if most < least {
        bail!(
            help = "Free some space on Windows' drive (Disk Cleanup, or move files off it), \
                    or turn hibernation and System Restore off for the install, then run this again.",
            "LosOS needs {} and Windows can give up only {}",
            size_text(least),
            size_text(most)
        );
    }
    Ok(match o.size {
        Some(s) if (least..=most).contains(&s) => s,
        Some(s) => {
            bail!(
                "--size {} is outside what fits: {} to {}",
                size_text(s),
                size_text(least),
                size_text(most)
            );
        }
        None => {
            let suggested = (64 * GIB).clamp(least, most);
            let answer = ask(&format!(
                "How much space should LosOS get, in GB? ({} to {}, Enter for {})",
                least / GIB,
                most / GIB,
                suggested / GIB
            ))?;
            if answer.is_empty() {
                suggested
            } else {
                let n: u64 = answer
                    .parse()
                    .map_err(|_| miette!("{answer} is not a whole number of GB"))?;
                if !(least..=most).contains(&(n * GIB)) {
                    bail!("{n} GB is outside {} to {}", least / GIB, most / GIB);
                }
                n * GIB
            }
        }
    })
}
