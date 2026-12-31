//! The machine itself: QEMU, until the machine is off.

mod devices;

use std::{
    io,
    process::{Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

use app_windows_machine::Port;

use self::devices::Devices;
use crate::{act::Act, card::Card, helper::Helper, places::Places, system::System};

/// A system's machine, which `linux-system@` runs.
pub struct Engine {
    system: System,
    places: Places,
}

impl Engine {
    pub fn of(system: System) -> Self {
        let places = Places::of(system);
        Self { system, places }
    }

    pub fn run(&self) -> Result<(), String> {
        let ended = self.boot().map_err(|why| why.to_string())?;
        let name = self.system.name();
        ended
            .success()
            .then_some(())
            .ok_or_else(|| format!("{name}'s QEMU ended with {ended}"))
    }

    fn boot(&self) -> io::Result<ExitStatus> {
        self.places.make()?;
        let machine = Act::machine(self.system);
        Places::give_sound(&machine.port(Port::Sound.number()))?;
        self.list_apps();
        if let Some(card) = Card::of(self.system) {
            let began = Instant::now();
            let ended = self.start(Some(&card))?;
            // A driver that cannot do it says so at once.
            if ended.success() || began.elapsed() > Duration::from_secs(20) {
                return Ok(ended);
            }
            eprintln!("starting again without the graphics card");
        }
        self.start(None)
    }

    /// QEMU and what serves its devices, until the machine is off.
    fn start(&self, card: Option<&Card>) -> io::Result<ExitStatus> {
        let devices = Devices::of(self.system, &self.places);
        let door = Act::machine(self.system).door();
        let helpers = [
            Helper::vsock(devices.vsock(), &door)?,
            Helper::store(devices.store())?,
        ];
        let mut qemu = Command::new("qemu-system-x86_64");
        qemu.args(devices.arguments()).stdin(Stdio::null());
        match card {
            Some(card) => qemu
                .args(card.arguments())
                .env("LD_LIBRARY_PATH", Card::libraries()),
            None => qemu.args(["-display", "none"]),
        };
        let ended = qemu.status();
        drop(helpers);
        ended
    }

    /// Keeps its apps in the app grid while it is on.
    fn list_apps(&self) {
        let desktop = Act::desktop(self.system);
        thread::spawn(move || {
            if let Err(why) = desktop.watch() {
                eprintln!("its apps are no longer listed: {why}");
            }
        });
    }
}
