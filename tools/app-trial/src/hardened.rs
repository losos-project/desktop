//! LosOS's runtimes, as losos-flatpak-mirror makes them of Flathub's
//! (nixos/pkgs/flatpak/mirror-script.nix), without a repository between.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Deserialize;

use crate::{Failure, kit::Kit, program::Program};

/// An entry of nixos/pkgs/flatpak/runtimes.json.
#[derive(Deserialize)]
struct Runtime {
    id: String,
    branches: Vec<String>,
}

/// The folder that stands in for an installation's `runtime`.
#[derive(Debug)]
pub struct Hardened {
    folder: PathBuf,
    ours: BTreeSet<(String, String)>,
    preload: String,
}

impl Hardened {
    pub fn at(folder: PathBuf, kit: &Kit) -> Result<Self, Failure> {
        let list: Vec<Runtime> = serde_json::from_slice(&fs::read(kit.path("runtimes.json"))?)?;
        fs::create_dir_all(&folder)?;
        // The extensions are Flathub's own, and found where the apps are.
        let platforms = list.into_iter().filter(|r| r.id.ends_with(".Platform"));
        Ok(Self {
            folder,
            ours: platforms
                .flat_map(|r| r.branches.into_iter().map(move |b| (r.id.clone(), b)))
                .collect(),
            preload: fs::read_to_string(kit.path("preload"))?,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Makes the ones that are not there yet, of those `apps` has.
    pub fn add_missing(&self, apps: &Path, kit: &Kit) -> Result<(), Failure> {
        for (id, branch) in &self.ours {
            let place = Path::new(id).join("x86_64").join(branch);
            let theirs = apps.join("runtime").join(&place);
            if theirs.exists() && !self.folder.join(&place).exists() {
                self.add(&theirs, &self.folder.join(&place), kit)?;
            }
        }
        Ok(())
    }

    /// The files are the same ones, by hard links. Ours are added, and none
    /// of theirs is written to.
    fn add(&self, theirs: &Path, place: &Path, kit: &Kit) -> Result<(), Failure> {
        let parent = place.parent().ok_or("a runtime without a folder")?;
        fs::create_dir_all(parent)?;
        let half = parent.join(".half-made");
        Program::output(
            Command::new("cp")
                .args(["--archive", "--link"])
                .args([theirs, &half]),
        )?;
        let files = half.join("active/files");
        Program::output(
            Command::new("cp")
                .args([
                    "--recursive",
                    "--remove-destination",
                    "--no-target-directory",
                ])
                .arg(kit.path("overlay/usr"))
                .arg(&files),
        )?;
        let metadata = half.join("active/metadata");
        let text = fs::read_to_string(&metadata)?;
        let (before, after) = text
            .split_once("[Environment]\n")
            .ok_or("a runtime without an environment")?;
        fs::remove_file(&metadata)?;
        let preload = self.preload.trim();
        let ours = format!("{before}[Environment]\nLD_PRELOAD={preload}\n{after}");
        fs::write(&metadata, ours)?;
        fs::rename(half, place)?;
        Ok(())
    }
}
