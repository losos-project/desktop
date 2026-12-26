//! The install, once there is room for it: the same steps whether the disk
//! is the running Windows machine's (windows.rs) or an image file
//! (image.rs), with [`Target`] standing for what differs.
use miette::{Result, WrapErr};

use crate::disk::{self, Device};
use crate::fat;
use crate::layout::Plan;
use crate::release::{Arch, Release};

mod console;
mod files;

pub use console::Console;
pub use files::{Files, fetch_files};

/// Where Limine goes on the ESP, beside Windows' own boot manager rather
/// than over the removable-media path, which is Windows' fallback.
/// limine.nix puts the same file at the same path on an ESP of LosOS's own.
/// The name is `grub<arch>.efi` because that is the file Fedora's shim loads
/// from beside itself (nixos/modules/shim.nix); the bytes are Limine.
#[must_use]
pub fn loader_path(arch: &Arch) -> String {
    format!("EFI/losos/grub{}.efi", arch.efi)
}

/// Limine's menu beside the loader. The UKI is on the XBOOTLDR partition,
/// so the path names that partition's GUID rather than the ESP.
fn limine_conf(uki: &str, boot: &crate::guid::Guid) -> String {
    format!(
        "\
timeout: 3
serial: yes
wallpaper_style: centered
backdrop: 0a0e12
term_background: 800a0e12
term_foreground: e2e8ee
term_background_bright: 48b3c0
term_foreground_bright: 0a0e12
interface_branding: LosOS Desktop
interface_branding_colour: 48b3c0
interface_help_colour: 94a2b0

/LosOS Desktop
    comment: LosOS Desktop
    protocol: efi
    path: guid({boot}):/EFI/Linux/{uki}
"
    )
}

/// The ESP's record of the files this program put there, so `--uninstall`
/// removes those and nothing it found already there.
pub const MARKER: &str = "EFI/losos/losos-windows-installer.txt";

pub struct EspFile<'a> {
    pub path: String,
    pub bytes: &'a [u8],
    /// Whether a file already there is replaced or left as it is.
    pub replace: bool,
}

/// What differs between installing onto Windows' disk and onto an image.
pub trait Target {
    /// The disk the partitions are on.
    fn device(&mut self) -> &mut Device;
    /// Adds the plan's partitions to the partition table.
    ///
    /// # Errors
    /// When the table cannot be read or written.
    fn add_partitions(&mut self, plan: &Plan) -> Result<()>;
    /// Writes files onto the ESP and returns the paths that were not there
    /// before.
    ///
    /// # Errors
    /// When the ESP cannot be reached or written.
    fn put_esp(&mut self, files: &[EspFile]) -> Result<Vec<String>>;
    /// Registers `loader` on the ESP with the firmware, first in the order.
    ///
    /// # Errors
    /// When the firmware does not take the entry.
    fn add_boot_entry(&mut self, description: &str, loader: &str) -> Result<()>;
    /// Takes back whatever the calls above did, as far as it can.
    ///
    /// # Errors
    /// When some of it could not be taken back.
    fn undo(&mut self) -> Result<()>;
}

/// One install: the release, and where it goes.
pub struct Install<'a> {
    pub plan: &'a Plan,
    pub release: &'a Release,
    pub files: &'a Files,
    pub arch: &'a Arch,
    /// The image's id, which the release's files are named after.
    pub id: &'a str,
    /// Limine's EFI program. Its menu is [`limine_conf`], written beside it.
    pub loader: &'a [u8],
}

impl Install<'_> {
    /// Carries it out on `target`, saying each step in `report`.
    ///
    /// # Errors
    /// When a step fails. What was done until then is [`Target::undo`]'s.
    pub fn run(&self, target: &mut dyn Target, report: &mut Console) -> Result<()> {
        let Install {
            plan,
            release,
            files,
            ..
        } = *self;
        report.step("Adding LosOS's partitions");
        target.add_partitions(plan)?;

        for (title, part, path) in [
            (
                "Writing the system's hash tree",
                &plan.verity,
                &files.verity,
            ),
            ("Writing the system", &plan.usr, &files.usr),
        ] {
            report.step(title);
            disk::write_xz(
                target.device(),
                part.start,
                part.size,
                path,
                |done, total| report.progress(done, total),
            )?;
        }

        report.step("Writing the boot partition");
        let uki = format!("EFI/Linux/{}", release.uki_name(self.id));
        fat::format(
            target.device(),
            plan.boot.start,
            plan.boot.size,
            *b"LOSOS BOOT ",
            &[(uki.as_str(), files.uki.as_path())],
        )?;

        report.step("Adding Limine to the EFI system partition");
        let loader = loader_path(self.arch);
        let conf = limine_conf(&release.uki_name(self.id), &plan.boot.uuid);
        let mut created = target.put_esp(&[
            EspFile {
                path: loader.clone(),
                bytes: self.loader,
                replace: true,
            },
            EspFile {
                path: "EFI/losos/limine.conf".into(),
                bytes: conf.as_bytes(),
                replace: true,
            },
        ])?;
        created.push(MARKER.to_owned());
        let marker = created.join("\n") + "\n";
        target
            .put_esp(&[EspFile {
                path: MARKER.into(),
                bytes: marker.as_bytes(),
                replace: true,
            }])
            .wrap_err("recording what was added to the ESP")?;

        report.step("Adding LosOS to the firmware's boot menu");
        target.add_boot_entry("LosOS", &format!("\\{}", loader.replace('/', "\\")))?;
        Ok(())
    }
}
