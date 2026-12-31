//! Opening the image of a disc, or an archive: Windows mounts or unpacks it,
//! and the installer on it starts.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use app_server_core::Installer;

/// A file that has a folder in it.
pub enum Disc {
    Image(PathBuf),
    Archive(PathBuf),
}

impl Disc {
    /// Told from the ending, which is what Windows goes by too.
    pub fn of(file: &Path) -> Option<Self> {
        let ending = file.extension()?.to_str()?.to_lowercase();
        Some(match ending.as_str() {
            "iso" | "img" => Self::Image(file.to_owned()),
            "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "txz" | "zst" => {
                Self::Archive(file.to_owned())
            }
            _ => return None,
        })
    }

    /// What Explorer is to open: the installer, or the folder if only the
    /// person can tell what to start, or the file itself if it is broken.
    pub fn target(&self) -> PathBuf {
        let (folder, file) = match self {
            Self::Image(file) => (Self::mount(file), file),
            Self::Archive(file) => (Self::unpack(file), file),
        };
        match folder {
            Ok(folder) => Installer::of(&folder).unwrap_or(folder),
            Err(why) => {
                eprintln!("{}: {why}", file.display());
                file.clone()
            }
        }
    }

    /// The drive that the image is, mounted now or before.
    fn mount(image: &Path) -> Result<PathBuf, String> {
        // The path is no part of the script, so that nothing in it is read
        // as one.
        let script = "$ErrorActionPreference = 'Stop'; $path = $env:LOSOS_DISC; \
                      if (-not (Get-DiskImage -ImagePath $path).Attached) { \
                      Mount-DiskImage -ImagePath $path | Out-Null }; \
                      foreach ($try in 1..50) { \
                      $letter = (Get-DiskImage -ImagePath $path | Get-Volume).DriveLetter; \
                      if ($letter) { \"${letter}:\\\"; break }; Start-Sleep -Milliseconds 200 }";
        let mut command = Command::new("powershell.exe");
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("LOSOS_DISC", image);
        let drive = Self::run(&mut command)?;
        let drive = drive.trim();
        if drive.is_empty() {
            return Err("it has no drive".into());
        }
        Ok(PathBuf::from(drive))
    }

    /// Unpacks the archive into a folder beside it.
    fn unpack(archive: &Path) -> Result<PathBuf, String> {
        let folder = (1..=100)
            .map(|number| match number {
                1 => archive.with_extension(""),
                _ => archive.with_extension(number.to_string()),
            })
            .find(|folder| !folder.exists())
            .ok_or("there is no free name for its folder")?;
        fs::create_dir(&folder).map_err(|e| e.to_string())?;
        // Windows' own, which leaves out names that lead out of the folder.
        let mut command = Command::new("tar.exe");
        command.arg("-xf").arg(archive).arg("-C").arg(&folder);
        Self::run(&mut command).map(|_| folder)
    }

    /// Runs it to its end with no console window, and gives what it said.
    fn run(command: &mut Command) -> Result<String, String> {
        let no_window = 0x0800_0000;
        let ran = command.creation_flags(no_window).output();
        let ran = ran.map_err(|e| e.to_string())?;
        if ran.status.success() {
            return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
        }
        Err(String::from_utf8_lossy(&ran.stderr).into_owned())
    }
}
