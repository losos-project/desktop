//! org.losos.Machines on the system bus: what programs ask for that changes a
//! machine. Which machines there are, they read themselves.

mod disks;

use std::{sync::Arc, time::Duration};

use blocking::unblock;
use losos_machine_leases::LeaseFile;
use zbus::{Connection, interface, message::Header};

use crate::{Agent, Error, Keeper, Name, Note, Result, caller::Caller, error::Failure, unit::Unit};
use disks::Disks;

/// The service.
#[derive(Clone, Debug, Default)]
pub struct Service {
    keeper: Arc<Keeper>,
}

impl Service {
    /// Where the service is on the bus.
    #[must_use]
    pub const fn path() -> &'static str {
        "/org/losos/Machines"
    }
    /// What it is called there.
    #[must_use]
    pub const fn name() -> &'static str {
        "org.losos.Machines"
    }

    /// Serves until the bus is gone.
    ///
    /// # Errors
    /// The name is taken, or there is no bus.
    pub fn serve() -> zbus::Result<()> {
        let service = Service::default();
        let bus = zbus::blocking::connection::Builder::system()?
            .serve_at(Service::path(), service.clone())?
            .serve_at(Service::path(), Disks::of(service))?
            .name(Service::name())?
            .build()?;
        for message in zbus::blocking::MessageIterator::from(&bus) {
            message?;
        }
        Ok(())
    }

    /// Does `work`, which waits, on a thread for that, if whoever asks may
    /// manage machines.
    async fn managed<T: Send + 'static>(
        &self,
        bus: &Connection,
        header: &Header<'_>,
        work: impl FnOnce(&Keeper) -> Result<T> + Send + 'static,
    ) -> Result<T, Failure> {
        Caller::of(bus, header).await?.may_manage().await?;
        let keeper = Arc::clone(&self.keeper);
        Ok(unblock(move || work(&keeper)).await?)
    }
}

#[interface(name = "org.losos.Machines")]
impl Service {
    /// Keeps a definition, in place of the machine's one before.
    async fn define(
        &self,
        xml: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        let caller = Caller::of(bus, &header).await?;
        caller.may_manage().await?;
        let proposal = self.keeper.propose(&xml)?;
        if let Some(person) = proposal.person()
            && caller.user() != 0
            && *person != caller.person()?
        {
            let another = "you may not make another person's machine".to_owned();
            return Err(Error::Refused(another).into());
        }
        caller
            .may_give(proposal.name().text(), proposal.wants(), proposal.before())
            .await?;
        Ok(self.keeper.define(&proposal)?)
    }

    /// Removes a machine that does not run. Its disks stay.
    async fn remove(
        &self,
        name: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.managed(bus, &header, move |keeper| {
            keeper.remove(&Name::new(&name)?)
        })
        .await
    }

    /// Starts a machine, unless it runs.
    async fn start(
        &self,
        name: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.managed(bus, &header, move |keeper| {
            let name = Name::new(&name)?;
            keeper.store().read(&name)?;
            Unit::start(&name)
        })
        .await
    }

    /// Asks a machine to shut down.
    async fn shut_down(
        &self,
        name: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.managed(bus, &header, move |_| Unit::shut_down(&Name::new(&name)?))
            .await
    }

    /// Turns a machine off at once.
    async fn power_off(
        &self,
        name: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.managed(bus, &header, move |_| Unit::power_off(&Name::new(&name)?))
            .await
    }

    /// Has a machine start with the computer, or not.
    async fn set_autostart(
        &self,
        name: String,
        wanted: bool,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.managed(bus, &header, move |keeper| {
            let name = Name::new(&name)?;
            keeper.store().read(&name)?;
            keeper.store().note(&name, Note::Autostart, wanted)
        })
        .await
    }

    /// Asks the agent in a machine, for at most so many seconds.
    async fn agent(
        &self,
        name: String,
        command: String,
        seconds: u32,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<String, Failure> {
        let patience = Duration::from_secs(seconds.clamp(1, 600).into());
        self.managed(bus, &header, move |_| {
            Agent::ask(&Name::new(&name)?, &command, patience)
        })
        .await
    }

    /// Lets whoever asks at a machine's screen, and gives its SPICE socket.
    async fn screen(
        &self,
        name: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<String, Failure> {
        let user = Caller::of(bus, &header).await?.user();
        self.managed(bus, &header, move |_| {
            Unit::open_screen(&Name::new(&name)?, user)
        })
        .await
    }

    /// Whether a running machine is `running`, `paused` or `suspended`, and
    /// whether its agent has started. Everyone may know.
    async fn status(&self, name: String) -> Result<(String, bool), Failure> {
        Ok(unblock(move || Unit::status(&Name::new(&name)?)).await?)
    }

    /// The addresses a machine has on its network. Everyone may know them, as
    /// they may its definition.
    fn addresses(&self, name: &str) -> Result<Vec<String>, Failure> {
        let xml = self.keeper.store().read(&Name::new(name)?)?;
        let leases = LeaseFile::default().leases();
        let leases = leases.map_err(Error::file("the machines' addresses"))?;
        let addresses = leases.of(&xml);
        Ok(addresses.iter().map(ToString::to_string).collect())
    }
}
