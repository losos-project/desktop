//! Shutting a machine down as its power button would.

use std::{
    io::{self, BufRead as _, BufReader, Write as _},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use crate::places::Places;

/// The machine's power button, which QEMU presses.
pub struct Power {
    control: PathBuf,
}

impl Power {
    pub fn of(places: &Places) -> Self {
        let control = Self::control(places);
        Self { control }
    }

    /// Where QEMU takes orders.
    pub fn control(places: &Places) -> PathBuf {
        places.runtime().join("control")
    }

    /// Presses it, and waits until the machine is off: systemd ends whatever
    /// is left of the unit once this returns.
    pub fn off(&self) -> Result<(), String> {
        self.press().map_err(|why| why.to_string())?;
        let Some(main) = std::env::var_os("MAINPID") else {
            return Ok(());
        };
        let machine = Path::new("/proc").join(main);
        while machine.exists() {
            thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    fn press(&self) -> io::Result<()> {
        let mut stream = BufReader::new(UnixStream::connect(&self.control)?);
        stream
            .get_ref()
            .set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut line = String::new();
        // It greets first, then answers each order.
        stream.read_line(&mut line)?;
        for order in ["qmp_capabilities", "system_powerdown"] {
            writeln!(stream.get_mut(), "{{\"execute\":\"{order}\"}}")?;
            line.clear();
            stream.read_line(&mut line)?;
        }
        Ok(())
    }
}
