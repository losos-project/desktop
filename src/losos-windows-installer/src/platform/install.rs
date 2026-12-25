//! Installing beside the Windows that is running: what will change is said
//! and confirmed first, and C: gets its space back when the install fails.
use losos_windows_installer::config;
use losos_windows_installer::guid::Guid;
use losos_windows_installer::install::{self, Boot, Console, Target};
use losos_windows_installer::layout::{self, MIB, size_text};
use losos_windows_installer::windows::{self as win, BitLocker, Disk, Layout, WindowsTarget};
use miette::{IntoDiagnostic, Result, bail, miette};

use super::size::choose_size;
use super::{BITLOCKER_REBOOTS, cache, check, system_disk};
use crate::ask;
use crate::options::Options;
use crate::settings::{choose_release, settings};

pub(super) fn install(o: &Options) -> Result<()> {
    println!("LosOS installer\n");
    let s = settings(o)?;
    let machine = win::machine()?;
    check(&machine, &s.arch)?;

    let (drive, disk, table, windows) = system_disk()?;
    let offset = windows.StartingOffset as u64;
    if Layout::type_of(&windows) != losos_windows_installer::guid::types::MICROSOFT_BASIC_DATA {
        bail!("{drive} is not an ordinary Windows partition");
    }
    if table.esp().is_none() {
        bail!("the disk Windows is on has no EFI system partition");
    }
    let c_size = windows.PartitionLength as u64;
    let behind = table
        .free_behind(offset)
        .expect("the partition is in the table");

    let release = choose_release(&s, &cache())?;
    println!(
        "Newest release: LosOS {} from {}",
        release.version,
        s.source.describe()
    );

    let size = choose_size(o, &machine, &drive, c_size, &behind)?;
    let shrink = size.saturating_sub(behind.len()).div_ceil(MIB) * MIB;
    let new_c = c_size - shrink;

    println!("\nThis will:");
    if shrink > 0 {
        println!(
            "  - shrink {drive} from {} to {}",
            size_text(c_size),
            size_text(new_c)
        );
    }
    println!(
        "  - install LosOS {} into the {} behind it",
        release.version,
        size_text(shrink + behind.len())
    );
    println!("  - add Limine to the EFI system partition and make it start first,");
    println!("    so every start offers LosOS and Windows");
    if machine.fast_startup {
        println!("  - turn Windows' fast startup off");
    }
    if machine.bitlocker == BitLocker::On {
        println!(
            "  - suspend BitLocker on {drive} until Windows has started {BITLOCKER_REBOOTS} times,"
        );
        println!("    so it does not ask for the recovery key after the boot menu changes.");
        println!("    Have the recovery key at hand anyway (aka.ms/myrecoverykey).");
    }
    println!("Back up anything you cannot lose first. Nothing changes until you confirm.");
    if o.dry_run {
        println!("\n--dry-run: stopping here.");
        return Ok(());
    }
    if !o.yes && ask("\nType install to go ahead:")? != "install" {
        bail!("nothing was changed");
    }

    let mut console = Console::default();
    let files = install::fetch_files(&s.source, &release, &cache(), &mut console)?;
    // The download took space on C:, so how far it shrinks is asked again.
    let (size_min, _) = win::supported_size(&drive)?;
    if new_c < size_min {
        bail!(
            "with the download on {drive}, it can only shrink to {}; free some space and run this again",
            size_text(size_min)
        );
    }

    if machine.fast_startup {
        console.step("Turning fast startup off");
        win::disable_fast_startup()?;
    }
    if machine.bitlocker == BitLocker::On {
        console.step("Suspending BitLocker");
        win::suspend_bitlocker(&drive, BITLOCKER_REBOOTS)?;
    }
    if shrink > 0 {
        console.step(&format!("Shrinking {drive} (this can take a while)"));
        win::resize(&drive, new_c)?;
    }

    let result = (|| -> Result<()> {
        let table = disk.read_layout()?;
        let region = table
            .free_behind(offset)
            .ok_or_else(|| miette!("{drive} moved while it was being shrunk"))?;
        let plan = layout::plan(
            region,
            &release,
            &s.arch,
            config::IMAGE_ID,
            config::USR_SIZE,
            machine.ram,
            Guid::new_v4(),
        )?;
        let mut target = WindowsTarget::new(Disk::open(disk.number)?, &table)?;
        let boot = Boot { loader: &s.loader };
        install::run(
            &mut target,
            &plan,
            &release,
            &files,
            &s.arch,
            config::IMAGE_ID,
            &boot,
            &mut console,
        )
        .inspect_err(|_| {
            if let Err(undo) = target.undo() {
                eprintln!("{undo:?}");
            }
        })
    })();
    if let Err(e) = result {
        if shrink > 0 {
            eprintln!("\nGiving {drive} its space back.");
            if let Err(grow) = win::resize(&drive, c_size) {
                eprintln!("{grow:?}");
            }
        }
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(cache());

    println!("\n\nLosOS is installed. At the next start the boot menu offers LosOS and");
    println!("Windows; LosOS's first start finishes setting up its disk and asks for an account.");
    if !o.yes && ask("Restart now? [y/N]")?.eq_ignore_ascii_case("y") {
        std::process::Command::new("shutdown")
            .args(["/r", "/t", "0"])
            .status()
            .into_diagnostic()?;
    }
    Ok(())
}
