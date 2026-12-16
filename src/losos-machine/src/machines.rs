//! The machines that exist: listing, starting, stopping and removing them.

use losos_libvirt::{Connection, Domain, ErrorCode, Undefine};
use miette::{IntoDiagnostic, WrapErr, miette};
use tracing::{info, warn};

use crate::{Name, Names, Store};

/// libvirt's machines, on one connection.
pub struct Machines<'a> {
    pub connection: &'a Connection,
}

impl Machines<'_> {
    fn find(&self, name: &str) -> miette::Result<Domain> {
        Name::check_machine(name)?;
        self.connection
            .lookup_domain_by_name(name)
            .map_err(|error| {
                if error.is(ErrorCode::NoDomain) {
                    miette!("there is no machine called {name}")
                } else {
                    miette!("cannot find the machine {name}: {error}")
                }
            })
    }

    fn running(&self, domain: &Domain) -> miette::Result<bool> {
        self.connection.domain_is_active(domain).into_diagnostic()
    }

    /// Print every machine: its name, state and title.
    ///
    /// # Errors
    /// The daemon refuses.
    pub fn list(&self) -> miette::Result<()> {
        let mut domains = self.connection.list_all_domains().into_diagnostic()?;
        domains.sort_by(|a, b| a.name.cmp(&b.name));
        println!("{:<34}{:<12}Title", "Name", "State");
        for domain in &domains {
            let state = self.connection.domain_state(domain).into_diagnostic()?.0;
            let title = self.connection.domain_xml(domain).ok().and_then(|xml| {
                roxmltree::Document::parse(&xml).ok().and_then(|doc| {
                    doc.descendants()
                        .find(|node| node.has_tag_name("title"))
                        .and_then(|node| node.text().map(str::to_owned))
                })
            });
            println!(
                "{:<34}{:<12}{}",
                domain.name,
                Self::state_name(state),
                title.unwrap_or_default()
            );
        }
        Ok(())
    }

    /// What libvirt's `virDomainState` number means.
    fn state_name(state: u32) -> &'static str {
        match state {
            1 => "running",
            2 => "blocked",
            3 => "paused",
            4 => "shutting down",
            5 => "shut off",
            6 => "crashed",
            7 => "suspended",
            _ => "unknown",
        }
    }

    /// Start the machine, unless it runs.
    ///
    /// # Errors
    /// No such machine, or the daemon refuses.
    pub fn start(&self, name: &str) -> miette::Result<()> {
        let domain = self.find(name)?;
        if !self.running(&domain)? {
            info!("start the machine {name}");
            self.connection.domain_create(&domain).into_diagnostic()?;
        }
        Ok(())
    }

    /// Ask the machine to shut down, as its power button would, if it runs.
    ///
    /// # Errors
    /// No such machine, or the daemon refuses.
    pub fn stop(&self, name: &str) -> miette::Result<()> {
        let domain = self.find(name)?;
        if self.running(&domain)? {
            info!("ask the machine {name} to shut down");
            self.connection.domain_shutdown(&domain).into_diagnostic()?;
        }
        Ok(())
    }

    /// Power the machine off at once, as pulling its plug would, if it runs.
    ///
    /// # Errors
    /// No such machine, or the daemon refuses.
    pub fn kill(&self, name: &str) -> miette::Result<()> {
        let domain = self.find(name)?;
        if self.running(&domain)? {
            info!("power off the machine {name}");
            self.connection.domain_destroy(&domain).into_diagnostic()?;
        }
        Ok(())
    }

    /// Power the machine off and delete it and its own disk: not the template
    /// under it, and not its CDs, which other machines may be given too. The
    /// UEFI variables libvirt keeps for it go too, which would otherwise greet
    /// the next machine of the same name; a TPM's state goes unasked.
    ///
    /// # Errors
    /// No such machine, or the daemon refuses.
    pub fn remove(&self, name: &str) -> miette::Result<()> {
        let domain = self.find(name)?;
        let disk = self
            .connection
            .domain_xml(&domain)
            .into_diagnostic()
            .wrap_err("cannot read the machine's definition")?;
        let disk = Self::own_disk(&disk);
        self.kill(name)?;
        info!("delete the machine {name} and its disk");
        self.connection
            .undefine_domain(&domain, &[Undefine::Nvram])
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot delete the machine {name}"))?;
        let Some(disk) = disk else {
            warn!("the machine's disk is not a volume of a pool, so it stays");
            return Ok(());
        };
        let store = Store::open(self.connection)?;
        match store.find(&disk)? {
            Some(volume) => store.delete(&volume),
            None => Ok(()),
        }
    }

    /// The pool volume of the disk the guest sees as `vda`, if it is one.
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
