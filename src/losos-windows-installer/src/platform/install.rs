//! Installing beside the Windows that is running: what will change is said
//! and confirmed first, and C: gets its space back when the install fails.
use losos_windows_installer::install::Console;
use miette::{IntoDiagnostic, Result, bail};

use super::cache;
use crate::ask;
use crate::options::Options;

mod job;

use job::Job;

pub(super) fn install(o: &Options) -> Result<()> {
    println!("LosOS installer\n");
    let job = Job::prepare(o)?;
    job.describe();
    if o.dry_run {
        println!("\n--dry-run: stopping here.");
        return Ok(());
    }
    if !o.yes && ask("\nType install to go ahead:")? != "install" {
        bail!("nothing was changed");
    }

    let mut console = Console::default();
    let files = job.fetch(&mut console)?;
    job.make_room(&mut console)?;
    if let Err(e) = job.write(&files, &mut console) {
        job.give_back();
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
