//! The steps of an install, each with what the ones before it found out.
use losos_windows_installer::config;
use losos_windows_installer::guid::{Guid, types};
use losos_windows_installer::install::{Console, Files, Install, Target, fetch_files};
use losos_windows_installer::layout::{self, MIB, size_text};
use losos_windows_installer::release::Release;
use losos_windows_installer::windows::{self as win, BitLocker, Disk, Layout, WindowsTarget};
use miette::{Result, bail, miette};

use super::super::size::choose_size;
use super::super::{BITLOCKER_REBOOTS, cache, check, system_disk};
use crate::options::Options;
use crate::settings::{Settings, choose_release, settings};

/// An install that was checked and can be confirmed.
pub(super) struct Job {
    settings: Settings,
    machine: win::Machine,
    release: Release,
    drive: String,
    disk: Disk,
    /// Where C: starts on the disk.
    offset: u64,
    /// How long C: is, and how long it will be.
    c_size: u64,
    new_c: u64,
    /// How much LosOS gets, free space behind C: included.
    size: u64,
}

impl Job {
    /// Checks the machine and its disk, and asks how much space LosOS gets.
    pub(super) fn prepare(o: &Options) -> Result<Job> {
        let settings = settings(o)?;
        let machine = win::machine()?;
        check(&machine, &settings.arch)?;

        let (drive, disk, table, windows) = system_disk()?;
        let offset = windows.StartingOffset.cast_unsigned();
        if Layout::type_of(&windows) != types::MICROSOFT_BASIC_DATA {
            bail!("{drive} is not an ordinary Windows partition");
        }
        if table.esp().is_none() {
            bail!("the disk Windows is on has no EFI system partition");
        }
        let c_size = windows.PartitionLength.cast_unsigned();
        let behind = table
            .free_behind(offset)
            .expect("the partition is in the table");

        let release = choose_release(&settings, &cache())?;
        println!(
            "Newest release: LosOS {} from {}",
            release.version,
            settings.source.describe()
        );

        let size = choose_size(o, &machine, &drive, c_size, &behind)?;
        let shrink = size.saturating_sub(behind.len()).div_ceil(MIB) * MIB;
        Ok(Job {
            settings,
            machine,
            release,
            drive,
            disk,
            offset,
            c_size,
            new_c: c_size - shrink,
            size: shrink + behind.len(),
        })
    }

    fn shrinks(&self) -> bool {
        self.new_c < self.c_size
    }

    /// Says what the install will change.
    pub(super) fn describe(&self) {
        let drive = &self.drive;
        println!("\nThis will:");
        if self.shrinks() {
            println!(
                "  - shrink {drive} from {} to {}",
                size_text(self.c_size),
                size_text(self.new_c)
            );
        }
        println!(
            "  - install LosOS {} into the {} behind it",
            self.release.version,
            size_text(self.size)
        );
        println!("  - add Limine to the EFI system partition and make it start first,");
        println!("    so every start offers LosOS and Windows");
        if self.machine.fast_startup {
            println!("  - turn Windows' fast startup off");
        }
        if self.machine.bitlocker == BitLocker::On {
            println!(
                "  - suspend BitLocker on {drive} until Windows has started {BITLOCKER_REBOOTS} times,"
            );
            println!("    so it does not ask for the recovery key after the boot menu changes.");
            println!("    Have the recovery key at hand anyway (aka.ms/myrecoverykey).");
        }
        println!("Back up anything you cannot lose first. Nothing changes until you confirm.");
    }

    /// Downloads the release, and checks that C: can still shrink.
    pub(super) fn fetch(&self, console: &mut Console) -> Result<Files> {
        let files = fetch_files(&self.settings.source, &self.release, &cache(), console)?;
        // The download took space on C:, so how far it shrinks is asked again.
        let (size_min, _) = win::supported_size(&self.drive)?;
        if self.new_c < size_min {
            bail!(
                "with the download on {}, it can only shrink to {}; free some space and run this again",
                self.drive,
                size_text(size_min)
            );
        }
        Ok(files)
    }

    /// Turns off what stands in the way, and shrinks C:.
    pub(super) fn make_room(&self, console: &mut Console) -> Result<()> {
        if self.machine.fast_startup {
            console.step("Turning fast startup off");
            win::disable_fast_startup()?;
        }
        if self.machine.bitlocker == BitLocker::On {
            console.step("Suspending BitLocker");
            win::suspend_bitlocker(&self.drive, BITLOCKER_REBOOTS)?;
        }
        if self.shrinks() {
            console.step(&format!("Shrinking {} (this can take a while)", self.drive));
            win::resize(&self.drive, self.new_c)?;
        }
        Ok(())
    }

    /// Installs into the space behind C:, or takes back what it did there.
    pub(super) fn write(&self, files: &Files, console: &mut Console) -> Result<()> {
        let table = self.disk.read_layout()?;
        let region = table
            .free_behind(self.offset)
            .ok_or_else(|| miette!("{} moved while it was being shrunk", self.drive))?;
        let plan = layout::plan(
            region,
            &self.release,
            &self.settings.arch,
            config::IMAGE_ID,
            config::USR_SIZE,
            self.machine.ram,
            Guid::new_v4(),
        )?;
        let mut target = WindowsTarget::new(Disk::open(self.disk.number)?, &table)?;
        let install = Install {
            plan: &plan,
            release: &self.release,
            files,
            arch: &self.settings.arch,
            id: config::IMAGE_ID,
            loader: &self.settings.loader,
        };
        install.run(&mut target, console).inspect_err(|_| {
            if let Err(undo) = target.undo() {
                eprintln!("{undo:?}");
            }
        })
    }

    /// Makes C: as long as it was.
    pub(super) fn give_back(&self) {
        if self.shrinks() {
            eprintln!("\nGiving {} its space back.", self.drive);
            if let Err(grow) = win::resize(&self.drive, self.c_size) {
                eprintln!("{grow:?}");
            }
        }
    }
}
