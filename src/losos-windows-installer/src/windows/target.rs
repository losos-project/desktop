//! Windows' disk as an install [`Target`].
use std::fs;

use miette::{IntoDiagnostic, Result, WrapErr, bail, miette};

use super::disk::Disk;
use super::esp::MountedEsp;
use super::firmware::{boot_entries, enable_firmware_access, get_variable, is_ours, set_variable};
use super::layout::{Layout, entry_for};
use crate::disk::Device;
use crate::efi;
use crate::guid::Guid;
use crate::install::{EspFile, Target};
use crate::layout::Plan;

pub struct WindowsTarget {
    disk: Disk,
    device: Device,
    esp_offset: u64,
    esp_uuid: Guid,
    /// The table before LosOS's partitions went in, for undo.
    before: Option<Layout>,
    esp_created: Vec<String>,
    boot_entry: Option<(u16, Vec<u16>)>,
}

impl WindowsTarget {
    /// The disk with `layout` as the target.
    ///
    /// # Errors
    /// When the disk has no ESP or cannot be opened again.
    pub fn new(disk: Disk, layout: &Layout) -> Result<WindowsTarget> {
        let esp = layout
            .esp()
            .ok_or_else(|| miette!("the disk Windows is on has no EFI system partition"))?;
        Ok(WindowsTarget {
            device: disk.device()?,
            esp_offset: esp.StartingOffset.cast_unsigned(),
            esp_uuid: Layout::uuid_of(esp),
            disk,
            before: None,
            esp_created: Vec::new(),
            boot_entry: None,
        })
    }

    /// The load option of `loader`, made from what the table says of the ESP.
    fn option_from_table(&self, description: &str, loader: &str) -> Result<Vec<u8>> {
        let layout = self.disk.read_layout()?;
        let esp = layout
            .esp()
            .ok_or_else(|| miette!("the ESP is gone from the partition table"))?;
        let partition = efi::Partition {
            number: esp.PartitionNumber,
            start_lba: esp.StartingOffset.cast_unsigned() / self.disk.sector,
            size_lba: esp.PartitionLength.cast_unsigned() / self.disk.sector,
            uuid: self.esp_uuid,
        };
        efi::load_option(description, &partition, loader)
            .ok_or_else(|| miette!("{loader} is too long for a boot entry"))
    }
}

impl Target for WindowsTarget {
    fn device(&mut self) -> &mut Device {
        &mut self.device
    }

    fn add_partitions(&mut self, plan: &Plan) -> Result<()> {
        let before = self.disk.read_layout()?;
        // SAFETY: GPT layout, checked by read_layout.
        let max = unsafe { before.header.Anonymous.Gpt.MaxPartitionCount } as usize;
        if before.entries.len() + 3 > max {
            bail!("the partition table has no room for three more partitions");
        }
        let mut after = before.clone();
        after
            .entries
            .extend(plan.partitions().iter().map(|p| entry_for(p)));
        self.before = Some(before);
        self.disk.write_layout(&after)?;
        // Read back: the driver can accept a layout and keep another.
        let written = self.disk.read_layout()?;
        for p in plan.partitions() {
            let found = written.at(p.start).is_some_and(|e| {
                e.PartitionLength.cast_unsigned() == p.size
                    && Layout::type_of(e) == p.type_guid
                    && Layout::uuid_of(e) == p.uuid
            });
            if !found {
                bail!(
                    "Windows did not keep the partition {} at {}",
                    p.label,
                    p.start
                );
            }
        }
        Ok(())
    }

    fn put_esp(&mut self, files: &[EspFile]) -> Result<Vec<String>> {
        let esp = MountedEsp::mount(self.disk.number, self.esp_offset)?;
        let mut created = Vec::new();
        for file in files {
            let path = esp.root.join(file.path.replace('/', "\\"));
            let existed = path.exists();
            if existed && !file.replace {
                continue;
            }
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)
                    .into_diagnostic()
                    .wrap_err_with(|| dir.display().to_string())?;
            }
            fs::write(&path, file.bytes)
                .into_diagnostic()
                .wrap_err_with(|| format!("writing {} on the ESP", file.path))?;
            if !existed {
                created.push(file.path.clone());
            }
        }
        self.esp_created.extend(created.iter().cloned());
        Ok(created)
    }

    fn add_boot_entry(&mut self, description: &str, loader: &str) -> Result<()> {
        enable_firmware_access()?;
        let (order, entries) = boot_entries()?;
        // Windows Boot Manager's entry leads the firmware to this ESP in the
        // form it is known to boot; LosOS's is the same with its own file.
        let windows = entries.iter().find(|(_, data)| {
            efi::file_path(data)
                .is_some_and(|p| p.eq_ignore_ascii_case(r"\EFI\Microsoft\Boot\bootmgfw.efi"))
        });
        let copied =
            windows.and_then(|(_, data)| efi::beside(data, self.esp_uuid, description, loader));
        let option = match copied {
            Some(option) => option,
            None => self.option_from_table(description, loader)?,
        };
        // A reinstall reuses LosOS's entry rather than adding another.
        let number = match entries.iter().find(|(_, d)| is_ours(d, loader)) {
            Some((n, _)) => *n,
            None => (0..=0xffffu16)
                .find(|n| {
                    !order.contains(n)
                        && get_variable(&efi::boot_variable(*n))
                            .ok()
                            .flatten()
                            .is_none()
                })
                .ok_or_else(|| miette!("the firmware has no free boot entry number"))?,
        };
        set_variable(&efi::boot_variable(number), &option)?;
        set_variable(
            "BootOrder",
            &efi::encode_order(&efi::with_first(&order, number)),
        )?;
        self.boot_entry = Some((number, order));
        Ok(())
    }

    fn undo(&mut self) -> Result<()> {
        let mut errors = Vec::new();
        if let Some((number, order)) = self.boot_entry.take()
            && let Err(e) = set_variable("BootOrder", &efi::encode_order(&order))
                .and_then(|()| set_variable(&efi::boot_variable(number), &[]))
        {
            errors.push(format!("{e:?}"));
        }
        if !self.esp_created.is_empty() {
            match MountedEsp::mount(self.disk.number, self.esp_offset) {
                Ok(esp) => {
                    for path in self.esp_created.drain(..) {
                        let _ = fs::remove_file(esp.root.join(path.replace('/', "\\")));
                    }
                }
                Err(e) => errors.push(format!("{e:?}")),
            }
        }
        if let Some(before) = self.before.take()
            && let Err(e) = self.disk.write_layout(&before)
        {
            errors.push(format!("{e:?}"));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            bail!("undoing the install failed: {}", errors.join("; "));
        }
    }
}
