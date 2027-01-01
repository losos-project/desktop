//! The first time: a system's image is downloaded and started, and gets what
//! its apps need from its own servers (nixos/pkgs/linux-systems/prepare).

use std::{fs, time::Duration};

use app_support_common::{range::Remote, size::Size, tool::Tool};
use losos_words::t;

use crate::{act::Act, image::Image, places::Places, system::System, unit::Unit};

/// The setup of a system, which `linux-system-setup@` runs.
pub struct Setup(System);

impl Setup {
    pub const fn of(system: System) -> Self {
        Self(system)
    }

    /// Everything there is to do, leaving the reason when it fails.
    pub fn run(&self) -> Result<(), String> {
        let places = Places::of(self.0);
        places.make().map_err(|error| error.to_string())?;
        places.give_up("");
        let name = self.0.name();
        let done = self.steps(&places);
        match &done {
            Ok(()) => Act::tell(
                &t!("%{name} is ready", name),
                t!("Its apps are in the app grid."),
            ),
            Err(why) => {
                places.give_up(why);
                Act::tell(&t!("%{name} could not be set up", name), why);
            }
        }
        done
    }

    fn steps(&self, places: &Places) -> Result<(), String> {
        if places.is_set_up() {
            return Ok(());
        }
        if !places.disk().exists() {
            self.has_room(places)?;
            self.download(places)?;
            Self::make_disk(places)?;
        }
        self.first_start(places)?;
        fs::write(places.ready(), "").map_err(|error| error.to_string())?;
        // Only a disk that never got here needed it.
        let _ = fs::remove_file(places.download());
        Ok(())
    }

    /// The free space a setup needs from its start to its end.
    const fn needed() -> u64 {
        8_000_000_000
    }

    fn has_room(&self, places: &Places) -> Result<(), String> {
        let df = ["--output=avail", "--block-size=1", "--"].map(AsRef::as_ref);
        let table = Tool::new("df", df.into_iter().chain([places.data().as_os_str()])).read();
        let free = table.and_then(|table| table.lines().nth(1)?.trim().parse::<u64>().ok());
        let left = Self::needed().saturating_sub(places.downloaded());
        match free {
            Some(free) if free < left => Err(t!(
                "%{name} needs %{needed} of free space to set itself up, and there is %{free}.",
                name = self.0.name(),
                needed = Size::of(left),
                free = Size::of(free)
            )),
            _ => Ok(()),
        }
    }

    fn download(&self, places: &Places) -> Result<(), String> {
        let (image, file) = (Image::of(self.0), places.download());
        if places.downloaded() > image.bytes() {
            // One of another image, from an older LosOS.
            fs::remove_file(&file).map_err(|error| error.to_string())?;
        }
        Remote::at(image.url()).save(0, image.bytes(), &file)?;
        let sum = Tool::new("sha256sum", [&file]).read().unwrap_or_default();
        if sum.split_whitespace().next() == Some(image.sha256()) {
            return Ok(());
        }
        // It would be found complete again, and be as wrong.
        let _ = fs::remove_file(&file);
        Err(t!(
            "%{name} did not arrive as its makers released it. Trying again downloads it again.",
            name = self.0.name()
        ))
    }

    /// The image with room for apps: the file grows as it is used, and the
    /// system grows its own partition when it starts.
    fn make_disk(places: &Places) -> Result<(), String> {
        let new = places.data().join("disk.new");
        fs::copy(places.download(), &new).map_err(|error| error.to_string())?;
        let resize = ["resize", "--quiet", "-f", "qcow2"].map(AsRef::as_ref);
        let size = ["64G".as_ref()];
        Tool::new(
            "qemu-img",
            resize.into_iter().chain([new.as_os_str()]).chain(size),
        )
        .run()?;
        fs::rename(&new, places.disk()).map_err(|error| error.to_string())
    }

    /// Its first start takes the time its downloads do. A machine that never
    /// got to its apps holds nothing of the person's, and may have been cut
    /// off half way, so another try begins with a new disk.
    fn first_start(&self, places: &Places) -> Result<(), String> {
        let started = Act::switch_on(self.0, Duration::from_mins(90));
        if started.is_err() {
            // Without it there is nothing to stop or remove.
            let _ = Unit::System.stop(self.0);
            let _ = fs::remove_file(places.disk());
        }
        started
    }
}
