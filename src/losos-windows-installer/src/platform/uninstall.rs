//! Taking LosOS back out, and giving its space to C:.
use losos_windows_installer::install::{self, Console};
use losos_windows_installer::layout::size_text;
use losos_windows_installer::windows::{self as win, BitLocker};
use miette::{Result, bail, miette};

use super::{BITLOCKER_REBOOTS, system_disk};
use crate::ask;
use crate::options::Options;
use crate::settings::settings;

pub(super) fn uninstall(o: &Options) -> Result<()> {
    println!("Removing LosOS\n");
    let s = settings(o)?;
    let (drive, disk, table, windows) = system_disk()?;
    let windows_end = (windows.StartingOffset + windows.PartitionLength).cast_unsigned();
    let usr = [s.arch.usr_type, s.arch.verity_type, s.arch.root_type];
    let ours = win::losos_partitions(&table, windows_end, &usr);
    let size: u64 = ours
        .iter()
        .map(|&i| table.entries[i].PartitionLength.cast_unsigned())
        .sum();
    let esp = table
        .esp()
        .ok_or_else(|| miette!("the disk Windows is on has no EFI system partition"))?;
    // Partitions of LosOS's kinds are not proof that this installer
    // made them: its marker on the ESP is.
    if !ours.is_empty()
        && !win::has_install_marker(disk.number, esp.StartingOffset.cast_unsigned())?
    {
        bail!(
            "this installer did not install LosOS on this disk (its marker is not on the EFI system partition), so it will not delete partitions"
        );
    }
    println!("This will remove Limine and LosOS's boot entry, and delete");
    println!(
        "{} partitions ({}) behind {drive}, giving their space back to it.",
        ours.len(),
        size_text(size)
    );
    for &i in &ours {
        println!(
            "  partition {} at {} ({})",
            i + 1,
            size_text(table.entries[i].StartingOffset.cast_unsigned()),
            size_text(table.entries[i].PartitionLength.cast_unsigned())
        );
    }
    println!("Everything in LosOS, its users' homes included, is lost.");
    if !o.yes && ask("\nType remove to go ahead:")? != "remove" {
        bail!("nothing was changed");
    }
    let mut console = Console::default();
    if win::bitlocker(&drive) == BitLocker::On {
        console.step("Suspending BitLocker");
        win::suspend_bitlocker(&drive, BITLOCKER_REBOOTS)?;
    }
    console.step("Removing the boot entry");
    let loader = format!("\\{}", install::loader_path(&s.arch).replace('/', "\\"));
    win::remove_boot_entry(&loader)?;
    console.step("Removing Limine from the EFI system partition");
    win::remove_esp_files(disk.number, esp.StartingOffset.cast_unsigned())?;
    if !ours.is_empty() {
        console.step("Deleting LosOS's partitions");
        win::remove_partitions(&disk, &table, &ours)?;
        console.step(&format!("Growing {drive}"));
        let (_, most) = win::supported_size(&drive)?;
        win::resize(&drive, most)?;
    }
    println!("\nLosOS is removed.");
    Ok(())
}
