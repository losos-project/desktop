//! What to tell someone whose PC stopped because a disk of `/home` is gone.
use std::fmt::Write;
use std::path::Path;

use crate::{Blocks, Layout};

/// A `/home` that has fewer disks than it was made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Absent {
    /// How many disks it spans.
    total: usize,
    /// The disks of it that are there, by the kernel's names.
    present: Vec<String>,
}

impl Absent {
    /// The partition of a `/home` over several disks on `disk`.
    #[must_use]
    pub fn home(blocks: &Blocks, disk: &str) -> Option<String> {
        let mut partitions = blocks.partitions().into_iter();
        partitions
            .find(|p| p.disk == disk && p.label.starts_with(Layout::HOME))
            .map(|p| p.name)
    }

    /// Reads what `btrfs filesystem show` says of `/home`, `None` when every
    /// disk is there. The label's number would not do: it is lower after a
    /// factory reset that missed a disk which then came back.
    #[must_use]
    pub fn parse(blocks: &Blocks, show: &str) -> Option<Self> {
        let total = show
            .split_once("Total devices ")
            .and_then(|(_, rest)| rest.split_whitespace().next()?.parse().ok())?;
        let present: Vec<String> = show
            .lines()
            .filter(|line| line.trim_start().starts_with("devid "))
            .filter_map(|line| blocks.disk_of(Path::new(line.split_once(" path ")?.1)))
            .collect();
        (present.len() < total).then_some(Self { total, present })
    }

    /// The message, for a text screen of 80 columns.
    #[must_use]
    pub fn message(&self, blocks: &Blocks) -> String {
        let mut disks = String::new();
        for disk in &self.present {
            let size = blocks.size(disk) / 1_000_000_000;
            let _ = writeln!(disks, "  {disk:<9} {size:>6} GB  {}", blocks.model(disk));
        }
        let (total, here) = (self.total, self.present.len());
        format!(
            "\nA DISK IS MISSING\n\n\
             Everyone's files are spread over {total} disks, and only {here} can be found:\n\n\
             {disks}\n\
             LosOS does not start without all of them. Nothing on them was changed.\n\
             Turn the PC off, check the cables of the missing disk, and turn it on again.\n\
             Or connect the disk now and press Enter.\n\n\
             If the disk is broken, its files are lost, and LosOS has to be installed again.\n"
        )
    }
}
