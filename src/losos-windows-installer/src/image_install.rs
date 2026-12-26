//! The same install into a disk image laid out like a Windows disk.
use losos_windows_installer::config;
use losos_windows_installer::guid::Guid;
use losos_windows_installer::image::Image;
use losos_windows_installer::install::{Console, Install, Target, fetch_files};
use losos_windows_installer::layout::{self, GIB};
use miette::Result;

use crate::options::Options;
use crate::settings::{choose_release, settings};

pub(super) fn image_install(o: &Options) -> Result<()> {
    let path = o.image.as_ref().expect("checked by the caller");
    let s = settings(o)?;
    let cache = std::env::temp_dir().join("losos-windows-installer");
    let release = choose_release(&s, &cache)?;
    let mut image = Image::open(path)?;
    let region = image.free_behind_windows()?;
    let ram = o.ram.unwrap_or(6 * GIB);
    let plan = layout::plan(
        region,
        &release,
        &s.arch,
        config::IMAGE_ID,
        config::USR_SIZE,
        ram,
        Guid::new_v4(),
    )?;
    println!(
        "Installing LosOS {} into {} behind Windows on {}",
        release.version,
        layout::size_text(region.len()),
        path.display()
    );
    let mut console = Console::default();
    let files = fetch_files(&s.source, &release, &cache, &mut console)?;
    let install = Install {
        plan: &plan,
        release: &release,
        files: &files,
        arch: &s.arch,
        id: config::IMAGE_ID,
        loader: &s.loader,
    };
    if let Err(e) = install.run(&mut image, &mut console) {
        if let Err(undo) = image.undo() {
            eprintln!("{undo:?}");
        }
        return Err(e);
    }
    println!("\nDone.");
    Ok(())
}
