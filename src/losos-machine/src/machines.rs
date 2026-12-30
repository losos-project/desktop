//! The machines that exist: listing, starting, stopping and removing them.

use std::process::Command;

use losos_machines::{Keeper, Kept, Machine};
use miette::{IntoDiagnostic, WrapErr, miette};
use tracing::{info, warn};

use crate::{Name, Names, ServiceMark, Store};

/// Every machine there is, for looking at them and for acting on one.
pub struct Machines {
    machines: losos_machines::Machines,
}

impl Machines {
    /// To look at them, which needs no permission.
    ///
    /// # Errors
    /// What runs them does not answer.
    pub fn look() -> miette::Result<Self> {
        let machines = losos_machines::Machines::look().into_diagnostic()?;
        Ok(Self { machines })
    }

    /// To start, stop and remove them too, which may ask for a password.
    ///
    /// # Errors
    /// What runs them does not answer, or refuses.
    pub fn manage() -> miette::Result<Self> {
        let machines = losos_machines::Machines::manage().into_diagnostic()?;
        Ok(Self { machines })
    }

    fn find(&self, name: &str) -> miette::Result<Machine> {
        Name::check_machine(name)?;
        self.machines
            .named(name)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot find the machine {name}"))?
            .ok_or_else(|| miette!("there is no machine called {name}"))
    }

    /// Print every machine: its name, state and title.
    ///
    /// # Errors
    /// What runs them does not answer.
    pub fn list(&self) -> miette::Result<()> {
        let mut rows = Vec::new();
        for (definition, running) in self.machines.listed().into_diagnostic()? {
            let document = roxmltree::Document::parse(&definition).into_diagnostic()?;
            let says = |tag| {
                document
                    .root_element()
                    .children()
                    .find(|node| node.has_tag_name(tag))
                    .and_then(|node| node.text())
                    .unwrap_or_default()
                    .to_owned()
            };
            rows.push((says("name"), running, says("title")));
        }
        rows.sort();
        println!("{:<34}{:<12}Title", "Name", "State");
        for (name, running, title) in rows {
            let state = if running { "running" } else { "shut off" };
            println!("{name:<34}{state:<12}{title}");
        }
        Ok(())
    }

    /// Start the machine, unless it runs.
    ///
    /// # Errors
    /// No such machine, or it does not start.
    pub fn start(&self, name: &str) -> miette::Result<()> {
        if !self.find(name)?.running {
            info!("start the machine {name}");
            self.machines.start(name).into_diagnostic()?;
        }
        Ok(())
    }

    /// Show the machine's own screen in a window, until that is closed.
    ///
    /// # Errors
    /// No such machine, it does not run or has no screen, or the window's
    /// program fails.
    pub fn screen(&self, name: &str) -> miette::Result<()> {
        self.find(name)?;
        let screen = self.machines.screen(name).into_diagnostic()?;
        let socket = screen.ok_or_else(|| miette!("the machine {name} shows no screen"))?;
        let shown = Command::new("remote-viewer")
            .arg(format!("--title={name}"))
            .arg("--")
            .arg(format!("spice+unix://{socket}"))
            .status()
            .into_diagnostic()
            .wrap_err("cannot run remote-viewer")?;
        shown
            .success()
            .then_some(())
            .ok_or_else(|| miette!("remote-viewer failed: {shown}"))
    }

    /// Ask the machine to shut down, as its power button would, if it runs.
    ///
    /// # Errors
    /// No such machine, or it cannot be asked.
    pub fn stop(&self, name: &str) -> miette::Result<()> {
        if self.find(name)?.running {
            info!("ask the machine {name} to shut down");
            self.machines.shut_down(name).into_diagnostic()?;
        }
        Ok(())
    }

    /// Power the machine off at once, as pulling its plug would, if it runs.
    ///
    /// # Errors
    /// No such machine, or it cannot be stopped.
    pub fn kill(&self, name: &str) -> miette::Result<()> {
        if self.find(name)?.running {
            info!("power off the machine {name}");
            self.machines.stop_now(name).into_diagnostic()?;
        }
        Ok(())
    }

    /// Power the machine off and delete it, its UEFI variables, its TPM and
    /// its own disk: not the template under it, and not its CDs, which other
    /// machines may be given too.
    ///
    /// # Errors
    /// No such machine, or it cannot be deleted.
    pub fn remove(&self, name: &str) -> miette::Result<()> {
        let definition = Self::kept(name)?;
        self.kill(name)?;
        info!("delete the machine {name} and its disk");
        let keeper = Keeper::open().into_diagnostic()?;
        keeper
            .remove(name)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot delete the machine {name}"))?;
        let Some(disk) = Self::own_disk(&definition) else {
            warn!("the machine's disk is not one of the machines' disks, so it stays");
            return Ok(());
        };
        let store = Store::of(&keeper);
        if store.has(&disk)? {
            store.delete(&disk)?;
        }
        Ok(())
    }

    /// Mark the machine as one the OS runs parts of itself in, if it is not
    /// yet. Only root may.
    ///
    /// # Errors
    /// No such machine, or the keeper refuses.
    pub fn mark_service(name: &str) -> miette::Result<()> {
        if let Some(marked) = ServiceMark::on(&Self::kept(name)?)? {
            info!("mark the machine {name} as the system's");
            let keeper = Keeper::open().into_diagnostic()?;
            keeper.define(&marked).into_diagnostic()?;
        }
        Ok(())
    }

    /// The definition of the machine `name`.
    fn kept(name: &str) -> miette::Result<String> {
        Name::check_machine(name)?;
        Kept::default()
            .definition(name)
            .into_diagnostic()
            .wrap_err("cannot read the machine's definition")?
            .ok_or_else(|| miette!("there is no machine called {name}"))
    }

    /// The machines' disk that the guest sees as `vda`, if it is one.
    fn own_disk(xml: &str) -> Option<String> {
        let doc = roxmltree::Document::parse(xml).ok()?;
        let disk = doc.descendants().find(|node| {
            node.has_tag_name("disk")
                && node.children().any(|child| {
                    child.has_tag_name("target")
                        && child.attribute("dev") == Some(Names::DISK_TARGET)
                })
        })?;
        let source = disk.children().find(|child| child.has_tag_name("source"))?;
        (source.attribute("pool") == Some(Names::POOL))
            .then(|| source.attribute("volume").map(str::to_owned))
            .flatten()
    }
}
