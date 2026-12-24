//! The Flatpak machine, through libvirt and the guest agent in it.
//!
//! libvirt decides who may: an administrator without being asked, anyone
//! else with an administrator's password, as for the Store.

use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::STANDARD};
use losos_libvirt::{Connection, Domain, ErrorCode};
use miette::{IntoDiagnostic, WrapErr, bail, miette};
use serde_json::{Value, json};

use crate::Address;

/// The machine and the connection it is reached on.
pub struct Agent {
    connection: Connection,
    domain: Domain,
}

/// How a program the agent ran ended.
#[derive(Debug, Eq, PartialEq)]
pub struct Ended {
    pub success: bool,
    /// What it wrote to its standard error.
    pub errors: String,
}

impl Agent {
    /// The machine's name (nixos/modules/flatpak-machine.nix).
    pub const MACHINE: &'static str = "flatpak";
    /// How long it may take to start: a slow disk, or no KVM.
    const START: Duration = Duration::from_mins(5);
    /// How long the agent may take to answer, in seconds. It is slow to read
    /// this program while the machine is still starting, more so without KVM.
    const ANSWER: i32 = 60;

    /// Finds the machine.
    ///
    /// # Errors
    /// libvirt is not there or refuses, or there is no such machine.
    pub fn find() -> miette::Result<Agent> {
        let connection = Connection::open(false)
            .map_err(|error| miette!("cannot reach the machines: {}", error.message()))?;
        let domain = connection
            .lookup_domain_by_name(Self::MACHINE)
            .map_err(|error| {
                if error.is(ErrorCode::NoDomain) {
                    miette!(
                        "Flatpak runs in a machine called {0}, and this computer has none. \
                         It is made when the computer starts: see \
                         `systemctl status losos-system-machines`",
                        Self::MACHINE
                    )
                } else {
                    miette!("cannot find the Flatpak machine: {}", error.message())
                }
            })?;
        Ok(Agent { connection, domain })
    }

    /// Starts the machine if it is off, and waits until its agent answers.
    ///
    /// # Errors
    /// It does not start, or stops again, or takes too long.
    pub fn start(&self) -> miette::Result<()> {
        if !self.running()? {
            eprintln!("Starting the Flatpak machine…");
            if let Err(error) = self.connection.domain_create(&self.domain) {
                // The desktop may have started it in between.
                if !self.running()? {
                    bail!("cannot start the Flatpak machine: {}", error.message());
                }
            }
        }
        let deadline = Instant::now() + Self::START;
        while self.call("guest-ping", &json!({})).is_err() {
            if !self.running()? {
                bail!("the Flatpak machine stopped while it was starting");
            }
            if Instant::now() > deadline {
                bail!("the Flatpak machine is on, and has not answered in five minutes");
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Ok(())
    }

    fn running(&self) -> miette::Result<bool> {
        self.connection
            .domain_is_active(&self.domain)
            .into_diagnostic()
            .wrap_err("cannot tell whether the Flatpak machine is on")
    }

    /// The running machine's address.
    ///
    /// # Errors
    /// It has none, or libvirt does not say.
    pub fn address(&self) -> miette::Result<Address> {
        let xml = self.connection.domain_xml(&self.domain).into_diagnostic()?;
        Address::of(&xml).ok_or_else(|| miette!("the Flatpak machine has no vsock address"))
    }

    /// Asks the agent something, and returns its answer.
    ///
    /// # Errors
    /// No answer, or a refusal.
    pub fn call(&self, what: &str, arguments: &Value) -> miette::Result<Value> {
        let question = json!({ "execute": what, "arguments": arguments }).to_string();
        let answer = self
            .connection
            .qemu_agent_command(&self.domain, &question, Self::ANSWER)
            .map_err(|error| miette!("the Flatpak machine: {}", error.message()))?
            .unwrap_or_default();
        let mut answer: Value = serde_json::from_str(&answer).into_diagnostic()?;
        Ok(answer["return"].take())
    }

    /// Runs a program in the machine as root, and returns its process there.
    ///
    /// # Errors
    /// No such program, or no answer.
    pub fn spawn(&self, path: &str, args: &[&str], input: &str) -> miette::Result<u64> {
        self.call(
            "guest-exec",
            &json!({
                "path": path,
                "arg": args,
                "input-data": STANDARD.encode(input),
                "capture-output": true,
            }),
        )?["pid"]
            .as_u64()
            .ok_or_else(|| miette!("the Flatpak machine did not say what it started"))
    }

    /// How that program ended, or `None` while it runs.
    ///
    /// # Errors
    /// No answer.
    pub fn ended(&self, pid: u64) -> miette::Result<Option<Ended>> {
        let status = self.call("guest-exec-status", &json!({ "pid": pid }))?;
        Ok((status["exited"] == json!(true)).then(|| Ended {
            success: status["exitcode"] == json!(0),
            errors: status["err-data"]
                .as_str()
                .and_then(|data| STANDARD.decode(data).ok())
                .map(|data| String::from_utf8_lossy(&data).trim().to_owned())
                .unwrap_or_default(),
        }))
    }
}
